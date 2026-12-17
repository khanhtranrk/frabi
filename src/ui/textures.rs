use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
    window::PrimaryWindow,
};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

use crate::Layout;

const CACHE_BYTES: usize = 64 * 1024 * 1024;

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub enum Kind {
    Cover,
    Hero,
    Logo,
    Icon,
}

#[derive(Component, Clone, Eq, Hash, PartialEq)]
pub struct Artwork(pub PathBuf, pub Kind);

impl Artwork {
    fn estimated_bytes(&self) -> usize {
        let (width, height) = match self.1 {
            Kind::Cover => (520, 780),
            Kind::Hero => (1600, 900),
            Kind::Logo => (600, 220),
            Kind::Icon => (256, 256),
        };
        width * height * 4
    }
}

enum Texture {
    Pending(Task<Option<Image>>),
    Ready(Handle<Image>, Vec2),
    Invalid,
}

struct Entry {
    texture: Texture,
    bytes: usize,
    last_used: u64,
}

#[derive(Resource, Default)]
pub struct Cache {
    entries: HashMap<Artwork, Entry>,
    bytes: usize,
    tick: u64,
}

impl Cache {
    pub fn clear(&mut self) {
        self.entries.clear();
        self.bytes = 0;
    }

    fn trim(&mut self, tick: u64) {
        while self.bytes > CACHE_BYTES {
            let Some(oldest) = self
                .entries
                .iter()
                .filter(|(_, entry)| entry.last_used != tick)
                .min_by_key(|(_, entry)| entry.last_used)
                .map(|(artwork, _)| artwork.clone())
            else {
                break;
            };
            if let Some(entry) = self.entries.remove(&oldest) {
                self.bytes = self.bytes.saturating_sub(entry.bytes);
            }
        }
    }
}

pub fn update(
    mut images: ResMut<Assets<Image>>,
    mut cache: ResMut<Cache>,
    mut slots: Query<(&Artwork, &ComputedNode, &mut ImageNode, &mut Node)>,
    time: Res<Time>,
    layout: Res<Layout>,
    window: Single<&Window, With<PrimaryWindow>>,
) {
    cache.tick = cache.tick.wrapping_add(1);
    let tick = cache.tick;
    let Cache {
        entries,
        bytes,
        tick: _,
    } = &mut *cache;
    for (artwork, computed, mut node, mut style) in &mut slots {
        let estimate = artwork.estimated_bytes();
        let entry = entries.entry(artwork.clone()).or_insert_with(|| Entry {
            texture: Texture::Pending(AsyncComputeTaskPool::get().spawn({
                let artwork = artwork.clone();
                async move { load(&artwork) }
            })),
            bytes: estimate,
            last_used: tick,
        });
        entry.last_used = tick;
        let was_pending = matches!(entry.texture, Texture::Pending(_));
        if let Texture::Pending(task) = &mut entry.texture
            && let Some(result) = block_on(poll_once(task))
        {
            entry.texture = match result {
                Some(image) => {
                    let byte_len = image.data.as_ref().map_or(0, Vec::len);
                    let size = image.size().as_vec2();
                    *bytes = (*bytes)
                        .saturating_sub(entry.bytes)
                        .saturating_add(byte_len);
                    entry.bytes = byte_len;
                    Texture::Ready(images.add(image), size)
                }
                None => {
                    *bytes = (*bytes).saturating_sub(entry.bytes);
                    entry.bytes = 0;
                    Texture::Invalid
                }
            };
        }
        if let Texture::Ready(handle, size) = &entry.texture {
            if node.image != *handle {
                node.image = handle.clone();
                node.color.set_alpha(if was_pending { 0. } else { 1. });
            }
            if node.color.alpha() < 1. {
                let opacity = (node.color.alpha() + time.delta_secs() * 6.).min(1.);
                node.color.set_alpha(opacity);
            }
            if matches!(artwork.1, Kind::Hero | Kind::Cover) {
                let dest = computed.size();
                if dest.x > 0. && dest.y > 0. {
                    let scale = (dest.x / size.x).max(dest.y / size.y);
                    let half = (dest / scale) * 0.5;
                    let center = *size * 0.5;
                    let rect = Some(Rect::from_corners(center - half, center + half));
                    if node.rect != rect {
                        node.rect = rect;
                    }
                }
            } else {
                let bounds = match artwork.1 {
                    Kind::Logo => Vec2::new((window.width() * 0.38).min(360.), 122.),
                    _ => Vec2::new((layout.cover_width * 0.52).min(84.), 84.),
                };
                let scale = (bounds / *size).min_element().min(1.);
                let (width, height) = (px(size.x * scale), px(size.y * scale));
                if style.width != width || style.height != height {
                    style.width = width;
                    style.height = height;
                }
            }
        }
    }
    cache.trim(tick);
}

fn load(Artwork(path, kind): &Artwork) -> Option<Image> {
    let mut reader = image::ImageReader::open(Path::new(path))
        .ok()?
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);
    let image = reader.decode().ok()?;
    let (width, height) = match kind {
        Kind::Cover => (520, 780),
        Kind::Hero => (1600, 900),
        Kind::Logo => (600, 220),
        Kind::Icon => (256, 256),
    };
    Some(Image::from_dynamic(
        image.thumbnail(width, height),
        true,
        RenderAssetUsages::default(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(bytes: usize, last_used: u64) -> Entry {
        Entry {
            texture: Texture::Invalid,
            bytes,
            last_used,
        }
    }

    #[test]
    fn cache_evicts_least_recently_used_artwork_over_budget() {
        let mut cache = Cache::default();
        let old = Artwork(PathBuf::from("old"), Kind::Cover);
        let recent = Artwork(PathBuf::from("recent"), Kind::Cover);
        cache
            .entries
            .insert(old.clone(), entry(CACHE_BYTES / 2 + 1, 1));
        cache
            .entries
            .insert(recent.clone(), entry(CACHE_BYTES / 2 + 1, 2));
        cache.bytes = CACHE_BYTES + 2;

        cache.trim(3);

        assert_eq!(cache.entries.len(), 1);
        assert!(cache.entries.contains_key(&recent));
        assert!(!cache.entries.contains_key(&old));
        assert_eq!(cache.bytes, CACHE_BYTES / 2 + 1);
    }

    #[test]
    fn cache_keeps_through_current_frame_artwork() {
        let mut cache = Cache::default();
        let current = Artwork(PathBuf::from("current"), Kind::Cover);
        cache
            .entries
            .insert(current.clone(), entry(CACHE_BYTES + 1, 5));
        cache.bytes = CACHE_BYTES + 1;

        cache.trim(5);

        assert!(cache.entries.contains_key(&current));
        assert_eq!(cache.bytes, CACHE_BYTES + 1);
    }
}
