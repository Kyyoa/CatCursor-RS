use std::env;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Coat {
    Black = 0,
    Orange = 1,
    Calico = 2,
    Jianzhou = 3,
}

impl Coat {
    pub fn parse(s: &str) -> Self {
        match s {
            "black" => Self::Black,
            "orange" => Self::Orange,
            "jianzhou" => Self::Jianzhou,
            _ => Self::Calico,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Black => "black",
            Self::Orange => "orange",
            Self::Calico => "calico",
            Self::Jianzhou => "jianzhou",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Black => Self::Orange,
            Self::Orange => Self::Calico,
            Self::Calico => Self::Jianzhou,
            Self::Jianzhou => Self::Black,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorStyle {
    CatnipWand = 0,
    SystemNative = 1,
    LaserDot = 3,
    Dot = 4,
}

impl CursorStyle {
    pub fn parse(s: &str) -> Self {
        match s {
            "wand" => Self::CatnipWand,
            "laser" => Self::LaserDot,
            "dot" => Self::Dot,
            _ => Self::SystemNative,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::CatnipWand => "wand",
            Self::SystemNative => "system",
            Self::LaserDot => "laser",
            Self::Dot => "dot",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SpriteBox {
    pub size: i32,
    pub anchor_x: f64,
    pub anchor_y: f64,
    pub yarn_size: i32,
}

#[derive(Debug, Clone)]
pub struct Config {
    pub coat: Coat,
    pub size_val: i32,
    pub cursor: CursorStyle,
    pub speed: i32,
    pub opacity_pct: i32,
    pub paw_pads: bool,
    pub max_fps: i32,
    pub auto_silence: bool,
    pub fun_anims: bool,
    pub yarn_ball: bool,
    pub ui_lang: String,
    pub ui_theme: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            coat: Coat::Calico,
            size_val: 78,
            cursor: CursorStyle::SystemNative,
            speed: 100,
            opacity_pct: 100,
            paw_pads: true,
            max_fps: 45,
            auto_silence: true,
            fun_anims: true,
            yarn_ball: true,
            ui_lang: "en".into(),
            ui_theme: "dark".into(),
        }
    }
}

impl Config {
    pub fn parse_size(s: &str) -> i32 {
        match s {
            "small" | "55" => 55,
            "large" | "100" => 100,
            _ => 78,
        }
    }

    pub fn parse_speed(s: &str) -> i32 {
        if s == "classic" || s == "2" {
            return 2;
        }
        let raw: i32 = s.parse().unwrap_or(100);
        if raw == 0 {
            100
        } else if raw == 1 {
            200
        } else {
            raw.clamp(50, 300)
        }
    }

    pub fn sprite_box(&self) -> SpriteBox {
        if self.size_val <= 55 {
            SpriteBox { size: 200, anchor_x: 100.0, anchor_y: 127.0, yarn_size: 180 }
        } else if self.size_val <= 78 {
            SpriteBox { size: 240, anchor_x: 120.0, anchor_y: 152.0, yarn_size: 220 }
        } else {
            SpriteBox { size: 300, anchor_x: 150.0, anchor_y: 190.0, yarn_size: 300 }
        }
    }

    pub fn path() -> PathBuf {
        #[cfg(target_os = "windows")]
        {
            let base = env::var_os("APPDATA")
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("."));
            return base.join("CatCursor-RS").join("config.ini");
        }
        #[cfg(target_os = "macos")]
        {
            let home = env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/tmp"));
            return home.join("Library").join("Application Support").join("CatCursor-RS").join("config.ini");
        }
        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        {
            let base = env::var_os("XDG_CONFIG_HOME")
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| {
                    let home = env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/tmp"));
                    home.join(".config")
                });
            base.join("catcursor").join("config.ini")
        }
    }

    pub fn apply_ini(&mut self, text: &str) {
        for raw in text.lines() {
            let line = raw.split('#').next().unwrap_or("").trim();
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let k = k.trim();
            let v = v.trim();
            match k {
                "coat" => self.coat = Coat::parse(v),
                "size" => self.size_val = Self::parse_size(v),
                "cursor" => self.cursor = CursorStyle::parse(v),
                "speed" => self.speed = Self::parse_speed(v),
                "opacity" => self.opacity_pct = v.parse().unwrap_or(100).clamp(20, 100),
                "paw_pads" => self.paw_pads = v == "true" || v == "1",
                "fps" => self.max_fps = v.parse().unwrap_or(45).clamp(15, 144),
                "auto_silence" => self.auto_silence = v == "true" || v == "1",
                "fun_anims" => self.fun_anims = v == "true" || v == "1",
                "yarn_ball" => self.yarn_ball = v == "true" || v == "1",
                "ui_lang" => self.ui_lang = if v == "id" { "id".into() } else { "en".into() },
                "ui_theme" => self.ui_theme = if v == "light" { "light".into() } else { "dark".into() },
                _ => {}
            }
        }
    }

    pub fn to_ini(&self) -> String {
        let size_name = if self.size_val <= 55 {
            "small"
        } else if self.size_val >= 100 {
            "large"
        } else {
            "medium"
        };
        format!(
            "coat={}\nsize={}\ncursor={}\nspeed={}\nopacity={}\npaw_pads={}\nfps={}\nauto_silence={}\nfun_anims={}\nyarn_ball={}\nui_lang={}\nui_theme={}\n",
            self.coat.as_str(),
            size_name,
            self.cursor.as_str(),
            self.speed,
            self.opacity_pct,
            self.paw_pads,
            self.max_fps,
            self.auto_silence,
            self.fun_anims,
            self.yarn_ball,
            self.ui_lang,
            self.ui_theme,
        )
    }

    pub fn load() -> Self {
        let mut cfg = Self::default();
        if let Ok(text) = fs::read_to_string(Self::path()) {
            cfg.apply_ini(&text);
        }
        cfg
    }

    pub fn save(&self) {
        let p = Self::path();
        if let Some(parent) = p.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(&p, self.to_ini());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ini_roundtrip_and_clamps() {
        let mut cfg = Config::default();
        cfg.apply_ini("coat=orange\nsize=large\ncursor=wand\nspeed=classic\nopacity=999\npaw_pads=false\nfps=10\nyarn_ball=false\nui_lang=id\n");
        assert_eq!(cfg.coat, Coat::Orange);
        assert_eq!(cfg.size_val, 100);
        assert_eq!(cfg.cursor, CursorStyle::CatnipWand);
        assert_eq!(cfg.speed, 2);
        assert_eq!(cfg.opacity_pct, 100);
        assert!(!cfg.paw_pads);
        assert_eq!(cfg.max_fps, 15);
        assert!(!cfg.yarn_ball);
        assert_eq!(cfg.ui_lang, "id");

        let serialized = cfg.to_ini();
        let mut cfg2 = Config::default();
        cfg2.apply_ini(&serialized);
        assert_eq!(cfg2.coat, Coat::Orange);
        assert_eq!(cfg2.speed, 2);
        assert_eq!(cfg2.cursor, CursorStyle::CatnipWand);
    }
}
