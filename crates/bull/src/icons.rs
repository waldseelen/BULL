use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use bull_core::item::{ItemId, Target};
use egui::{ColorImage, Context, TextureHandle, TextureOptions};

struct IconRequest {
    id: ItemId,
    target: Target,
}

struct IconResult {
    id: ItemId,
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

/// Asynchronous icon cache that extracts Windows shell icons on a dedicated worker thread
/// and uploads them as `egui::TextureHandle`s on the UI thread without blocking.
pub struct IconCache {
    textures: HashMap<ItemId, TextureHandle>,
    pending: HashSet<ItemId>,
    failed: HashSet<ItemId>,
    req_tx: Sender<IconRequest>,
    res_rx: Receiver<IconResult>,
}

impl IconCache {
    /// Spawns the background icon worker thread.
    #[must_use]
    pub fn new(repaint: impl Fn() + Send + 'static) -> Self {
        let (req_tx, req_rx) = mpsc::channel::<IconRequest>();
        let (res_tx, res_rx) = mpsc::channel::<IconResult>();

        let _ = thread::Builder::new()
            .name("bull-icon-worker".to_owned())
            .spawn(move || {
                while let Ok(req) = req_rx.recv() {
                    if let Ok((width, height, rgba)) =
                        bull_win::icons::extract_icon_rgba(&req.target, 32)
                    {
                        let _ = res_tx.send(IconResult {
                            id: req.id,
                            width,
                            height,
                            rgba,
                        });
                        repaint();
                    }
                }
            });

        Self {
            textures: HashMap::new(),
            pending: HashSet::new(),
            failed: HashSet::new(),
            req_tx,
            res_rx,
        }
    }

    /// Uploads any newly extracted icons into `egui` textures.
    pub fn poll(&mut self, ctx: &Context) {
        while let Ok(res) = self.res_rx.try_recv() {
            self.pending.remove(&res.id);
            let w = usize::try_from(res.width).unwrap_or(0);
            let h = usize::try_from(res.height).unwrap_or(0);
            if w == 0 || h == 0 || res.rgba.len() != w * h * 4 {
                self.failed.insert(res.id);
                continue;
            }
            let image = ColorImage::from_rgba_unmultiplied([w, h], &res.rgba);
            let tex = ctx.load_texture(format!("icon_{}", res.id), image, TextureOptions::LINEAR);
            self.textures.insert(res.id, tex);
        }
    }

    /// Returns a cached texture for `id`, or queues background extraction if not yet requested.
    pub fn get_or_request(&mut self, id: ItemId, target: &Target) -> Option<&TextureHandle> {
        if self.textures.contains_key(&id) {
            return self.textures.get(&id);
        }
        if !self.pending.contains(&id) && !self.failed.contains(&id) {
            self.pending.insert(id);
            let _ = self.req_tx.send(IconRequest {
                id,
                target: target.clone(),
            });
        }
        None
    }
}
