use crate::install::data;
use crate::worker::{Config, Devices};
use anyhow::{ensure, Result};
const PATH: &str = "settings.json";
pub fn read() -> Result<Option<Config>> {
    if !data(PATH).exists() {
        return Ok(None);
    }
    Ok(Some(decode(&std::fs::read(data(PATH))?)?))
}
fn decode(bytes: &[u8]) -> Result<Config> {
    let mut c: Config = serde_json::from_slice(bytes)?;
    if c.fps == 0 {
        (c.q, c.fps) = match c.q {
            0 => (0, 30),
            1 => (1, 30),
            2 => (1, 60),
            3 => (2, 60),
            _ => anyhow::bail!("Invalid quality"),
        };
        c.keys = crate::shortcuts::initial(c.seconds);
    }
    ensure!(
        c.q < crate::engine::RESOLUTIONS.len()
            && crate::engine::RATES.contains(&c.fps)
            && crate::shortcuts::valid(&c.keys)
            && matches!(c.seconds, 30 | 60 | 90 | 120)
            && !(c.screen && c.pc == "app"),
        "Invalid preferences"
    );
    c.options.feedback.normalize();
    c.options.levels = c.options.levels.map(|v| v.min(100));
    Ok(c)
}
pub fn store(c: &Config) -> Result<()> {
    let path = data("settings.json.tmp");
    std::fs::write(&path, serde_json::to_vec_pretty(c)?)?;
    std::fs::rename(path, data(PATH))?;
    Ok(())
}
pub fn first(d: &Devices) -> Config {
    let mut c = Config {
        screen: true,
        pc: "default".into(),
        seconds: 30,
        q: 1,
        fps: 30,
        keys: crate::shortcuts::initial(30),
        ..Default::default()
    };
    if let Some((name, id)) = d
        .screens
        .iter()
        .find(|x| x.0.contains("@ 0,0"))
        .or(d.screens.first())
    {
        c.label = name.clone();
        c.id = id.clone();
    }
    c
}
pub fn ready(c: &mut Config, d: &Devices) -> bool {
    let list = if c.screen { &d.screens } else { &d.windows };
    let Some(src) = list.iter().find(|x| x.1 == c.id) else {
        return false;
    };
    c.label = src.0.clone();
    audio_ready(c, d)
}
pub fn audio_ready(c: &Config, d: &Devices) -> bool {
    (c.pc == "app" || d.outputs.iter().any(|x| x.1 == c.pc))
        && d.inputs.iter().any(|x| x.1 == c.mic)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_presets() {
        for (index, preset) in [(0, 30), (1, 30), (1, 60), (2, 60)].into_iter().enumerate() {
            let old = serde_json::json!({"screen":true,"id":"display","label":"Primary","mic":"","pc":"default","seconds":60,"q":index});
            let c = decode(&serde_json::to_vec(&old).unwrap()).unwrap();
            assert_eq!((c.q, c.fps), preset);
            assert_eq!(c.keys[1].label(), "F8");
            let mut new = c.clone();
            new.keys = Default::default();
            assert_eq!(decode(&serde_json::to_vec(&new).unwrap()).unwrap(), new);
        }
    }
    #[test]
    fn restore() {
        let mut d = Devices::default();
        d.screens = vec![
            ("left".into(), "L".into()),
            ("primary @ 0,0".into(), "P".into()),
        ];
        d.outputs.push(("Default".into(), "default".into()));
        d.inputs.push(("Off".into(), "".into()));
        let mut c = first(&d);
        assert_eq!(c.id, "P");
        assert!(ready(&mut c, &d));
        c.seconds = 120;
        c.q = 2;
        c.fps = 120;
        c.keys[1] = crate::shortcuts::Key {
            code: 0x78,
            mods: 0,
        };
        c.mic = "USB".into();
        let mut saved: Config = serde_json::from_slice(&serde_json::to_vec(&c).unwrap()).unwrap();
        assert_eq!(saved, c);
        assert!(!ready(&mut saved, &d));
        d.inputs.push(("Mic".into(), "USB".into()));
        assert!(ready(&mut saved, &d));
        d.screens.pop();
        assert!(!ready(&mut saved, &d));
        assert_eq!(saved.id, "P");
    }
}
