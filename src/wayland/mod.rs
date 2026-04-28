use anyhow::{Context, Result};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;
use wayland_client::{
    delegate_noop,
    protocol::{wl_registry, wl_seat, wl_keyboard},
    Connection, Dispatch, QueueHandle,
};
use wayland_protocols_misc::zwp_input_method_v2::client::{
    zwp_input_method_manager_v2, zwp_input_method_v2,
};

pub struct WaylandConnection {
    pub connection: Connection,
    pub event_queue: wayland_client::EventQueue<AppState>,
    pub state: AppState,
}

pub struct ImeContext {
    pub buffer: String,
    pub candidates: Vec<String>,
    pub selected: usize,
}

impl Default for ImeContext {
    fn default() -> Self {
        Self {
            buffer: String::new(),
            candidates: Vec::new(),
            selected: 0,
        }
    }
}

pub struct AppState {
    pub running: bool,
    pub seat: Option<wl_seat::WlSeat>,
    pub ime_manager: Option<zwp_input_method_manager_v2::ZwpInputMethodManagerV2>,
    pub input_method: Option<zwp_input_method_v2::ZwpInputMethodV2>,
    pub activated: bool,
    pub ime_context: Mutex<ImeContext>,
    pub input_serial: u32,
    pub dict: Mutex<Dict>,
}

pub struct Dict {
    pinyin_to_hanzi: HashMap<String, Vec<String>>,
    enabled: bool,
}

impl Dict {
    pub fn new() -> Self {
        Self {
            pinyin_to_hanzi: HashMap::new(),
            enabled: true,
        }
    }
    
    pub fn load(&mut self, path: &Path) -> Result<()> {
        let content = std::fs::read_to_string(path)?;
        for line in content.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some((py, hz)) = line.split_once(' ') {
                let py = py.trim().to_lowercase();
                let hz = hz.trim().to_string();
                self.pinyin_to_hanzi.entry(py).or_insert_with(Vec::new).push(hz);
            }
        }
        tracing::info!("Loaded {} entries", self.pinyin_to_hanzi.len());
        Ok(())
    }
    
    pub fn lookup(&self, py: &str) -> Vec<String> {
        self.pinyin_to_hanzi
            .get(py)
            .map(|v| v.clone())
            .unwrap_or_default()
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            running: true,
            seat: None,
            ime_manager: None,
            input_method: None,
            activated: false,
            ime_context: Mutex::new(ImeContext::default()),
            input_serial: 0,
            dict: Mutex::new(Dict::new()),
        }
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for AppState {
    fn event(state: &mut Self, registry: &wl_registry::WlRegistry, event: wl_registry::Event, _: &(), _: &Connection, qh: &QueueHandle<Self>) {
        if let wl_registry::Event::Global { name, interface, .. } = event {
            match interface.as_str() {
                "wl_seat" => {
                    let seat = registry.bind::<wl_seat::WlSeat, _, _>(name, 1, qh, ());
                    state.seat = Some(seat);
                }
                "zwp_input_method_manager_v2" => {
                    let ime_manager = registry.bind::<zwp_input_method_manager_v2::ZwpInputMethodManagerV2, _, _>(name, 1, qh, ());
                    state.ime_manager = Some(ime_manager);
                }
                _ => {}
            }
        }
    }
}

delegate_noop!(AppState: ignore zwp_input_method_manager_v2::ZwpInputMethodManagerV2);
delegate_noop!(AppState: ignore wl_seat::WlSeat);
delegate_noop!(AppState: ignore wl_keyboard::WlKeyboard);

impl Dispatch<zwp_input_method_v2::ZwpInputMethodV2, ()> for AppState {
    fn event(state: &mut Self, im: &zwp_input_method_v2::ZwpInputMethodV2, event: <zwp_input_method_v2::ZwpInputMethodV2 as wayland_client::Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match event {
            zwp_input_method_v2::Event::Activate { .. } => {
                state.activated = true;
                state.input_method = Some(im.clone());
                tracing::info!("IME activated");
            }
            zwp_input_method_v2::Event::Deactivate { .. } => {
                state.activated = false;
                let mut ctx = state.ime_context.lock().unwrap();
                ctx.buffer.clear();
                ctx.candidates.clear();
                tracing::info!("IME deactivated");
            }
            _ => {}
        }
    }
}

impl WaylandConnection {
    pub fn new() -> Result<Self> {
        let connection = Connection::connect_to_env()
            .context("Failed to connect to Wayland display")?;
        
        let mut event_queue = connection.new_event_queue();
        let qh = event_queue.handle();
        
        let display = connection.display();
        display.get_registry(&qh, ());
        
        let mut state = AppState::default();
        event_queue.roundtrip(&mut state)?;
        
        if state.ime_manager.is_none() {
            anyhow::bail!("input-method-v2 not available");
        }
        
        tracing::info!("Connected to Wayland");
        
        Ok(Self {
            connection,
            event_queue,
            state,
        })
    }
    
    pub fn load_dict(&mut self, path: &Path) -> Result<()> {
        self.state.dict.lock().unwrap().load(path)
    }
    
    pub fn is_enabled(&self) -> bool {
        self.state.dict.lock().unwrap().enabled
    }
    
    pub fn toggle_mode(&self) {
        let mut dict = self.state.dict.lock().unwrap();
        dict.enabled = !dict.enabled;
    }
    
    pub fn handle_key(&self, key: u32) {
        if !self.state.activated {
            return;
        }
        
        let dict = self.state.dict.lock().unwrap();
        if !dict.enabled {
            drop(dict);
            return;
        }
        
        let mut ctx = self.state.ime_context.lock().unwrap();
        
        if self.is_ascii_letter(key) {
            let c = self.key_to_char(key);
            ctx.buffer.push(c);
            let py = ctx.buffer.clone();
            ctx.candidates = dict.lookup(&py);
            tracing::debug!("Buffer: '{}', Candidates: {:?}", py, ctx.candidates);
            drop(ctx);
            drop(dict);
            self.update_preedit();
            return;
        }
        
        if key == 32 {
            if !ctx.buffer.is_empty() && !ctx.candidates.is_empty() {
                let selected = ctx.candidates.get(0).cloned().unwrap_or_default();
                drop(ctx);
                drop(dict);
                self.commit_text(&selected);
                return;
            }
        }
        
        if key >= 49 && key <= 57 {
            let idx = (key - 49) as usize;
            if idx < ctx.candidates.len() {
                let selected = ctx.candidates[idx].clone();
                ctx.buffer.clear();
                ctx.candidates.clear();
                drop(ctx);
                drop(dict);
                self.commit_text(&selected);
                return;
            }
        }
        
        if key == 65307 {
            ctx.buffer.clear();
            ctx.candidates.clear();
            drop(ctx);
            drop(dict);
            self.cancel();
            return;
        }
    }
    
    fn is_ascii_letter(&self, key: u32) -> bool {
        (key >= 97 && key <= 122)
    }
    
    fn key_to_char(&self, key: u32) -> char {
        char::from_u32(key).unwrap_or(' ')
    }
    
    fn update_preedit(&self) {
        if let Some(im) = &self.state.input_method {
            let ctx = self.state.ime_context.lock().unwrap();
            if ctx.buffer.is_empty() {
                return;
            }
            
            let mut text = ctx.buffer.clone();
            if !ctx.candidates.is_empty() {
                text.push_str(" [");
                for (i, c) in ctx.candidates.iter().take(9).enumerate() {
                    if i > 0 {
                        text.push(' ');
                    }
                    text.push_str(c);
                }
                text.push(']');
            }
            
            let cursor = ctx.buffer.len() as i32;
            im.set_preedit_string(text, cursor, 0);
            im.commit(self.state.input_serial);
        }
    }
    
    fn commit_text(&self, text: &str) {
        if let Some(im) = &self.state.input_method {
            im.commit_string(text.to_string());
            im.commit(self.state.input_serial);
            
            let mut ctx = self.state.ime_context.lock().unwrap();
            ctx.buffer.clear();
            ctx.candidates.clear();
            
            tracing::info!("Committed: {}", text);
        }
    }
    
    fn cancel(&self) {
        if let Some(im) = &self.state.input_method {
            im.commit(self.state.input_serial);
            
            let mut ctx = self.state.ime_context.lock().unwrap();
            ctx.buffer.clear();
            ctx.candidates.clear();
        }
    }
    
    pub fn roundtrip(&mut self) -> Result<()> {
        self.event_queue.roundtrip(&mut self.state)?;
        Ok(())
    }
    
    pub fn flush(&self) -> Result<()> {
        self.connection.flush()?;
        Ok(())
    }
}