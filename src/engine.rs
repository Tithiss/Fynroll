use anyhow::{ensure, Result};
use serde_json::{json, Value};
use std::{
    ffi::{c_char, c_void, CStr, CString},
    ptr::null_mut as nil,
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};
type P = *mut c_void;
type S = *const c_char;
#[repr(C)]
struct Video {
    dll: S,
    fps: u32,
    den: u32,
    w: u32,
    h: u32,
    ow: u32,
    oh: u32,
    format: i32,
    adapter: u32,
    gpu: bool,
    cs: i32,
    range: i32,
    scale: i32,
}
#[link(name = "obs", kind = "raw-dylib")]
extern "C" {
    fn obs_startup(l: S, c: S, p: P) -> bool;
    fn obs_shutdown();
    fn obs_add_data_path(p: S);
    fn obs_reset_video(v: *mut Video) -> i32;
    fn obs_reset_audio(a: *const [u32; 2]) -> bool;
    fn obs_open_module(m: *mut P, path: S, data: S) -> i32;
    fn obs_init_module(m: P) -> bool;
    fn obs_post_load_modules();
    fn obs_get_source_properties(id: S) -> P;
    fn obs_properties_get(p: P, s: S) -> P;
    fn obs_property_list_item_name(p: P, i: usize) -> S;
    fn obs_property_list_item_string(p: P, i: usize) -> S;
    fn obs_property_list_item_count(p: P) -> usize;
    fn obs_properties_destroy(p: P);
    fn obs_data_create_from_json(s: S) -> P;
    fn obs_data_release(p: P);
    fn obs_source_create(id: S, n: S, s: P, h: P) -> P;
    fn obs_source_release(s: P);
    fn obs_source_get_width(s: P) -> u32;
    fn obs_source_get_height(s: P) -> u32;
    fn obs_scene_create_private(n: S) -> P;
    fn obs_scene_release(s: P);
    fn obs_scene_get_source(s: P) -> P;
    fn obs_scene_add(s: P, v: P) -> P;
    fn obs_sceneitem_set_bounds_type(i: P, t: i32);
    fn obs_sceneitem_set_bounds(i: P, v: *const [f32; 2]);
    fn obs_set_output_source(i: u32, s: P);
    fn obs_output_create(id: S, n: S, s: P, h: P) -> P;
    fn obs_output_release(o: P);
    fn obs_video_encoder_create(id: S, n: S, s: P, h: P) -> P;
    fn obs_get_encoder_codec(id: S) -> S;
    fn obs_audio_encoder_create(id: S, n: S, s: P, i: usize, h: P) -> P;
    fn obs_encoder_release(e: P);
    fn obs_get_video() -> P;
    fn obs_get_audio() -> P;
    fn obs_encoder_set_video(e: P, v: P);
    fn obs_encoder_set_audio(e: P, v: P);
    fn obs_output_set_video_encoder(o: P, e: P);
    fn obs_output_set_audio_encoder(o: P, e: P, i: usize);
    fn obs_output_start(o: P) -> bool;
    fn obs_output_get_last_error(o: P) -> S;
    fn obs_output_active(o: P) -> bool;
    fn obs_output_force_stop(o: P);
    fn obs_output_get_total_frames(o: P) -> i32;
    fn obs_output_get_proc_handler(o: P) -> P;
    fn obs_output_get_signal_handler(o: P) -> P;
    fn signal_handler_connect(h: P, s: S, f: unsafe extern "C" fn(P, P), p: P);
    fn proc_handler_call(h: P, s: S, cd: P) -> bool;
    fn obs_wait_for_destroy_queue() -> bool;
}
fn cs(s: &str) -> CString {
    CString::new(s).unwrap()
}
unsafe fn string(s: S) -> String {
    if s.is_null() {
        String::new()
    } else {
        CStr::from_ptr(s).to_string_lossy().into_owned()
    }
}
unsafe fn video(w: u32, h: u32, fps: u32) -> Result<()> {
    let mut v = Video {
        dll: c"libobs-d3d11".as_ptr(),
        fps,
        den: 1,
        w,
        h,
        ow: w,
        oh: h,
        format: 2,
        adapter: 0,
        gpu: true,
        cs: 2,
        range: 1,
        scale: 2,
    };
    let r = obs_reset_video(&mut v);
    ensure!(r == 0, "Direct3D setup failed ({r})");
    Ok(())
}
static CPU: AtomicBool = AtomicBool::new(false);
pub fn encoder_name() -> &'static str {
    if CPU.load(Ordering::Relaxed) {
        "CPU (x264)"
    } else {
        "NVENC"
    }
}
pub struct Engine;
impl Engine {
    pub fn init() -> Result<Self> {
        unsafe {
            obs_add_data_path(c"data/libobs/".as_ptr());
            ensure!(
                obs_startup(c"en-US".as_ptr(), c"cache".as_ptr(), nil()),
                "Capture startup failed"
            );
            let e = Self;
            ensure!(obs_reset_audio(&[48000, 2]), "Audio startup failed");
            video(320, 180, 2)?;
            for id in [
                "win-wasapi",
                "win-capture",
                "obs-ffmpeg",
                "obs-nvenc",
                "obs-x264",
            ] {
                if id == "obs-x264"
                    && !obs_get_encoder_codec(c"obs_nvenc_h264_tex".as_ptr()).is_null()
                {
                    continue;
                }
                if id == "obs-nvenc" && !std::path::Path::new("modules/obs-nvenc.dll").exists() {
                    continue;
                }
                let mut m = nil();
                // No win-capture data directory: no compatibility updater or game hook files.
                let r = obs_open_module(
                    &mut m,
                    cs(&format!("modules/{id}.dll")).as_ptr(),
                    cs(&format!("data/{id}")).as_ptr(),
                );
                let ok = r == 0 && obs_init_module(m);
                ensure!(ok || id == "obs-nvenc", "Could not load {id} ({r})");
            }
            obs_post_load_modules();
            CPU.store(
                obs_get_encoder_codec(c"obs_nvenc_h264_tex".as_ptr()).is_null(),
                Ordering::Relaxed,
            );
            Ok(e)
        }
    }
    pub fn choices(&self, id: &str, key: &str) -> Vec<(String, String)> {
        unsafe {
            let mut r = vec![];
            let p = obs_get_source_properties(cs(id).as_ptr());
            if !p.is_null() {
                let prop = obs_properties_get(p, cs(key).as_ptr());
                if !prop.is_null() {
                    for i in 0..obs_property_list_item_count(prop) {
                        let name = string(obs_property_list_item_name(prop, i));
                        let val = string(obs_property_list_item_string(prop, i));
                        if !val.is_empty() && val != "default" {
                            r.push((name, val));
                        }
                    }
                }
                obs_properties_destroy(p);
            }
            r
        }
    }
}
impl Drop for Engine {
    fn drop(&mut self) {
        unsafe {
            obs_wait_for_destroy_queue();
            obs_shutdown()
        }
    }
}
struct Object(P, unsafe extern "C" fn(P));
impl Drop for Object {
    fn drop(&mut self) {
        unsafe { (self.1)(self.0) }
    }
}
fn obj(p: P, f: unsafe extern "C" fn(P), name: &str) -> Result<Object> {
    ensure!(!p.is_null(), "Cannot create {name}");
    Ok(Object(p, f))
}
fn data(v: Value) -> Result<Object> {
    unsafe {
        obj(
            obs_data_create_from_json(cs(&v.to_string()).as_ptr()),
            obs_data_release,
            "settings",
        )
    }
}
fn source(id: &str, name: &str, v: Value) -> Result<Object> {
    unsafe {
        obj(
            obs_source_create(cs(id).as_ptr(), cs(name).as_ptr(), data(v)?.0, nil()),
            obs_source_release,
            id,
        )
    }
}
static SAVED: AtomicBool = AtomicBool::new(false);
unsafe extern "C" fn saved(_: P, _: P) {
    SAVED.store(true, Ordering::Release);
}
pub const MODES: [(&str, u32, u32, u32, u32); 4] = [
    ("Light", 1280, 720, 30, 5000),
    ("Balanced", 1920, 1080, 30, 9000),
    ("Smooth", 1920, 1080, 60, 15000),
    ("Ultra", 2560, 1440, 60, 25000),
];
pub struct Session {
    out: Object,
    src: Object,
    _scene: Object,
    pub since: Instant,
    pub fps: u32,
}
impl Session {
    pub fn start(
        _e: &Engine,
        kind: &str,
        id: &str,
        pc: &str,
        mic: &str,
        q: usize,
        seconds: u32,
        dir: &str,
    ) -> Result<Self> {
        unsafe {
            let (_, w, h, fps, rate) = MODES[q];
            video(w, h, fps)?;
            let settings = match kind {
                "window_capture" => {
                    json!({"window":id,"method":2,"priority":1,"cursor":true,"client_area":true})
                }
                "monitor_capture" => json!({"monitor_id":id,"capture_cursor":true}),
                "ffmpeg_source" => json!({"is_local_file":true,"local_file":id,"looping":true}),
                _ => anyhow::bail!("Unknown source"),
            };
            let src = source(kind, "Picture", settings)?;
            let scene = obj(
                obs_scene_create_private(c"Replay".as_ptr()),
                obs_scene_release,
                "scene",
            )?;
            let add = |s: P| -> Result<P> {
                let i = obs_scene_add(scene.0, s);
                ensure!(!i.is_null(), "Failed adding source");
                Ok(i)
            };
            let i = add(src.0)?;
            obs_sceneitem_set_bounds_type(i, 2);
            obs_sceneitem_set_bounds(i, &[w as f32, h as f32]);
            if !pc.is_empty() {
                let a = if pc == "app" {
                    source(
                        "wasapi_process_output_capture",
                        "Program",
                        json!({"window":id,"priority":1}),
                    )?
                } else {
                    source("wasapi_output_capture", "PC", json!({"device_id":pc}))?
                };
                add(a.0)?;
            }
            if !mic.is_empty() {
                let a = source(
                    "wasapi_input_capture",
                    "Microphone",
                    json!({"device_id":mic}),
                )?;
                add(a.0)?;
            }
            let cpu = CPU.load(Ordering::Relaxed);
            let v = if cpu {
                data(
                    json!({"rate_control":"CBR","bitrate":rate,"keyint_sec":1,"preset":"ultrafast","tune":"zerolatency","x264opts":format!("keyint={} scenecut=0",fps/4)}),
                )?
            } else {
                data(
                    json!({"rate_control":"cbr","bitrate":rate,"keyint_sec":1,"opts":format!("keyint={}",fps/4),"preset":"p3","multipass":"disabled","lookahead":false,"adaptive_quantization":false,"bf":0}),
                )?
            };
            let enc = obj(
                obs_video_encoder_create(
                    if cpu {
                        c"obs_x264"
                    } else {
                        c"obs_nvenc_h264_tex"
                    }
                    .as_ptr(),
                    cs(encoder_name()).as_ptr(),
                    v.0,
                    nil(),
                ),
                obs_encoder_release,
                encoder_name(),
            )?;
            let a = obj(
                obs_audio_encoder_create(
                    c"ffmpeg_aac".as_ptr(),
                    c"Stereo".as_ptr(),
                    data(json!({"bitrate":192}))?.0,
                    0,
                    nil(),
                ),
                obs_encoder_release,
                "AAC",
            )?;
            obs_encoder_set_video(enc.0, obs_get_video());
            obs_encoder_set_audio(a.0, obs_get_audio());
            let settings = data(
                json!({"directory":dir,"format":"replay-%CCYY%MM%DD-%hh%mm%ss","extension":"mp4","max_time_sec":seconds,"max_size_mb":128*(seconds/30)}),
            )?;
            let out = obj(
                obs_output_create(
                    c"replay_buffer".as_ptr(),
                    c"Buffer".as_ptr(),
                    settings.0,
                    nil(),
                ),
                obs_output_release,
                "replay buffer",
            )?;
            obs_output_set_video_encoder(out.0, enc.0);
            obs_output_set_audio_encoder(out.0, a.0, 0);
            signal_handler_connect(
                obs_output_get_signal_handler(out.0),
                c"saved".as_ptr(),
                saved,
                nil(),
            );
            obs_set_output_source(0, obs_scene_get_source(scene.0));
            let session = Self {
                out,
                src,
                _scene: scene,
                since: Instant::now(),
                fps,
            };
            ensure!(
                obs_output_start(session.out.0),
                "{} could not start. Close other recorders. {}",
                encoder_name(),
                string(obs_output_get_last_error(session.out.0))
            );
            Ok(session)
        }
    }
    pub fn frames(&self) -> i32 {
        unsafe { obs_output_get_total_frames(self.out.0) }
    }
    pub fn picture(&self) -> bool {
        unsafe { obs_source_get_width(self.src.0) > 0 && obs_source_get_height(self.src.0) > 0 }
    }
    pub fn active(&self) -> bool {
        unsafe { obs_output_active(self.out.0) }
    }
    pub fn save(&self) -> Result<()> {
        unsafe {
            ensure!(self.picture() && self.active(), "Source unavailable");
            SAVED.store(false, Ordering::Release);
            let mut cd = [0usize; 8];
            ensure!(
                proc_handler_call(
                    obs_output_get_proc_handler(self.out.0),
                    c"save".as_ptr(),
                    cd.as_mut_ptr().cast()
                ),
                "Save failed"
            );
            Ok(())
        }
    }
    pub fn saved(&self) -> bool {
        SAVED.swap(false, Ordering::AcqRel)
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        unsafe {
            if self.active() {
                obs_output_force_stop(self.out.0);
                for _ in 0..100 {
                    if !self.active() {
                        break;
                    }
                    thread::sleep(Duration::from_millis(10));
                }
            }
            obs_set_output_source(0, nil());
        }
    }
}
pub fn idle() {
    unsafe {
        obs_wait_for_destroy_queue();
        let _ = video(320, 180, 2);
    }
}

#[test]
#[ignore = "Needs a prepared runtime and synthetic media"]
fn replay_media() -> anyhow::Result<()> {
    let dir = std::env::var("FYNROLL_TEST_RUNTIME")?;
    std::env::set_current_dir(&dir)?;
    let engine = Engine::init()?;
    println!("Using {}", encoder_name());
    let session = Session::start(
        &engine,
        "ffmpeg_source",
        &std::env::var("FYNROLL_TEST_MEDIA")?,
        "",
        "",
        0,
        30,
        &dir,
    )?;
    thread::sleep(Duration::from_secs(4));
    assert!(session.frames() > 0);
    session.save()?;
    for _ in 0..100 {
        thread::sleep(Duration::from_millis(100));
        if session.saved() {
            drop(session);
            idle();
            return Ok(());
        }
    }
    anyhow::bail!("Save timed out")
}
