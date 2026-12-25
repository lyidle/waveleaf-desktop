use super::{
    lrc::Lyrics,
    queue::{PlayMode, Queue},
    registry::Plugin,
};
use anyhow::{Result, bail};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(super) struct Product {
    lyrics: Lyrics,
    queue: Queue,
    mode: PlayMode,
}

impl Product {
    pub(super) fn apply(item: &Plugin, _: &str) -> String {
        item.content.clone()
    }

    pub(super) fn request(&mut self, op: &str, a: &str, b: &str, n: i64) -> Result<String> {
        Ok(match op {
            "clock" => {
                let seconds = n.max(0) / 1000;
                format!("{}:{:02}", seconds / 60, seconds % 60)
            }
            "lyrics" => {
                self.lyrics = Lyrics::parse(a);
                self.lyrics.rows()
            }
            "index" => self.lyrics.index(n).to_string(),
            "mode" => {
                self.mode = match a {
                    "order" => PlayMode::Sequential,
                    "one" => PlayMode::RepeatOne,
                    "loop" => PlayMode::RepeatAll,
                    "shuffle" => PlayMode::Shuffle,
                    _ => return Ok("0".into()),
                };
                self.queue.shuffle(self.mode.shuffled());
                "1".into()
            }
            "queue" => {
                let ids: Vec<_> = a
                    .lines()
                    .filter(|id| !id.is_empty())
                    .map(PathBuf::from)
                    .collect();
                if b.is_empty() || !ids.iter().any(|v| v == Path::new(b)) {
                    return Ok("0".into());
                }
                self.queue = Queue::new(ids, Path::new(b), self.mode.shuffled());
                "1".into()
            }
            "select" => {
                let Some(index) =
                    (0..self.queue.len()).find(|&i| self.queue.at(i) == Some(Path::new(a)))
                else {
                    return Ok("0".into());
                };
                self.queue.select(index);
                "1".into()
            }
            "next" => {
                let mode = if a == "ended" {
                    self.mode
                } else {
                    PlayMode::RepeatAll
                };
                self.queue
                    .advance(n == 0, mode, |_| true)
                    .and_then(Path::to_str)
                    .unwrap_or("")
                    .into()
            }
            "later" | "append" => {
                self.queue.insert(a.lines().filter(|key| !key.is_empty()).map(Into::into).collect(), op == "later");
                (0..self.queue.len())
                    .filter_map(|i| self.queue.at(i)?.to_str())
                    .collect::<Vec<_>>()
                    .join("\n")
            }
            "drop" => {
                self.queue.retain(|path| path != Path::new(a));
                self.queue
                    .current()
                    .and_then(Path::to_str)
                    .unwrap_or("")
                    .into()
            }
            _ => bail!("Unknown operation"),
        })
    }
}
