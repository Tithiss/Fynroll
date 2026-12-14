use crate::install::data;
use crate::worker::{Config, Devices};
use anyhow::{ensure, Result};
const PATH: &str = "settings.json";
pub fn read() -> Result<Option<Config>> {
    if !data(PATH).exists() {
        return Ok(None);
    }
    let c: Config = serde_json::from_slice(&std::fs::read(data(PATH))?)?;
    ensure!(
        c.q < crate::engine::MODES.len()
            && matches!(c.seconds, 30 | 60 | 90 | 120)
            && !(c.screen && c.pc == "app"),
        "Invalid preferences"
    );
    Ok(Some(c))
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
    (c.pc == "app" || d.outputs.iter().any(|x| x.1 == c.pc))
        && d.inputs.iter().any(|x| x.1 == c.mic)
}
#[cfg(test)]
mod tests {
    use super::*;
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
        c.q = 3;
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
