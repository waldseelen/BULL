//! Engine and logo artwork, rasterised once per theme.
use super::*;

pub fn svg(id: &str, path: &str, light: bool) -> Option<Vec<u8>> {
    use resvg::{
        tiny_skia::*,
        usvg::{self, TreeParsing},
    };
    let custom = if !path.is_empty() && local_root(path) {
        std::fs::read(expand(path))
            .ok()
            .filter(|x| x.len() < 2097152)
    } else {
        None
    };
    let data = if let Some(bytes) = &custom {
        bytes.as_slice()
    } else {
        match id {
            "chatgpt" => include_bytes!("../assets/engines/chatgpt.svg").as_slice(),
            "claude" => include_bytes!("../assets/engines/claude.svg").as_slice(),
            "gemini" => include_bytes!("../assets/engines/gemini.svg").as_slice(),
            "github" => include_bytes!("../assets/engines/github.svg").as_slice(),
            "google" => include_bytes!("../assets/engines/google.svg").as_slice(),
            "perplexity" => include_bytes!("../assets/engines/perplexity.svg").as_slice(),
            "youtube" => include_bytes!("../assets/engines/youtube.svg").as_slice(),
            "youtubemusic" => include_bytes!("../assets/engines/youtubemusic.svg").as_slice(),
            "bull" => include_bytes!("../assets/logo/bull.svg").as_slice(),
            _ => return None,
        }
    };
    let raw = usvg::Tree::from_data(data, &usvg::Options::default()).ok()?;
    let tree = resvg::Tree::from_usvg(&raw);
    let mut p = Pixmap::new(64, 64)?;
    tree.render(
        Transform::from_scale(64. / tree.size.width(), 64. / tree.size.height()),
        &mut p.as_mut(),
    );
    let mut buf = p.take();
    for x in buf.as_chunks_mut::<4>().0 {
        x.swap(0, 2);
        if light && matches!(id, "bull" | "github") {
            x[0] = 0;
            x[1] = 0;
            x[2] = 0
        }
    }
    Some(buf)
}
