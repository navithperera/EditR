//! Window-relative targets. A model proposes one point, never an action.
use super::{
    capture::{Apartment, Physical, Target},
    guard,
};
use regex::Regex;
use std::sync::LazyLock;
use windows::{
    Graphics::Imaging::{BitmapAlphaMode, BitmapDecoder, BitmapPixelFormat},
    Media::Ocr::OcrEngine,
    Storage::Streams::{DataWriter, InMemoryRandomAccessStream},
    Win32::{System::Com::*, UI::Accessibility::*},
};

type Point = (i32, i32);
pub(super) const MISS: &str = "Couldn’t verify a unique target. No click was sent.";
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Pair {
    x: f64,
    y: f64,
}
static BARE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"^\{\s*"x"\s*:\s*(\d+(?:\.\d+)?)\s*,\s*(\d+(?:\.\d+)?)\s*\}$"#).unwrap()
});
fn point(s: &str, fast: bool) -> Option<(f64, f64)> {
    let s = s.rsplit("</think>").next()?.trim();
    let (mut x, y) = if let Ok(p) = serde_json::from_str::<Pair>(s) {
        (p.x, p.y)
    } else if let Ok([x, y]) = serde_json::from_str::<[f64; 2]>(s) {
        (x, y)
    } else if let Some(v) = s.strip_prefix('(').and_then(|v| v.strip_suffix(')')) {
        let (x, y) = v.split_once(',')?;
        (x.trim().parse().ok()?, y.trim().parse().ok()?)
    } else {
        let cap = BARE.captures(s)?;
        (cap[1].parse().ok()?, cap[2].parse().ok()?)
    };
    if !(0.0..=1000.).contains(&x) || !(0.0..=1000.).contains(&y) {
        return None;
    }
    if fast && x < 300. {
        x = ((x + 23.) / 1.08).clamp(0., 300.)
    }
    Some((x, y))
}

#[derive(Clone, Debug)]
struct BoxLabel {
    name: String,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}
impl BoxLabel {
    fn center(&self) -> Point {
        (
            self.left + (self.right - self.left) / 2,
            self.top + (self.bottom - self.top) / 2,
        )
    }
    fn gap(&self, (x, y): Point) -> f64 {
        f64::from((self.left - x).max(x - self.right).max(0))
            .hypot(f64::from((self.top - y).max(y - self.bottom).max(0)))
    }
}
fn snap(p: Point, boxes: &[BoxLabel], scale: f64) -> Option<&BoxLabel> {
    let mut near = vec![];
    for b in boxes {
        let (w, h) = (b.right - b.left, b.bottom - b.top);
        if w <= 0 || h <= 0 || w as f64 > 240. * scale || h as f64 > 120. * scale {
            continue;
        }
        let d = b.gap(p) / scale;
        near.push((d, i64::from(w) * i64::from(h), b));
    }
    near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let &(d, _, b) = near.first()?;
    (d == 0. || (d <= 24. && near.get(1).is_none_or(|other| other.0 >= (2. * d).max(6.))))
        .then_some(b)
}
fn unique(boxes: &[BoxLabel], name: &str) -> Result<Option<Point>, &'static str> {
    let mut matches = boxes
        .iter()
        .filter(|b| b.name.to_lowercase() == name.to_lowercase());
    let first = matches.next().map(BoxLabel::center);
    if matches.next().is_some() {
        Err(MISS)
    } else {
        Ok(first)
    }
}
fn controls(t: &Target, w: u32, h: u32) -> Result<Vec<BoxLabel>, &'static str> {
    if t.screen {
        // The whole screen is read with OCR; the window walk below is Notepad's.
        return Ok(vec![]);
    }
    let _dpi = Physical::enter().ok_or(MISS)?;
    let bounds = guard::bounds(t, w, h)?;
    let mut out = vec![];
    unsafe {
        let uia: IUIAutomation =
            CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).map_err(|_| MISS)?;
        let root = uia.ElementFromHandle(t.hwnd()).map_err(|_| MISS)?;
        let condition = uia.CreateTrueCondition().map_err(|_| MISS)?;
        let items = root
            .FindAll(TreeScope_Descendants, &condition)
            .map_err(|_| MISS)?;
        let n = items.Length().map_err(|_| MISS)?;
        if !(0..=512).contains(&n) {
            return Err(MISS);
        }
        for i in 0..n {
            let item = items.GetElement(i).map_err(|_| MISS)?;
            if item.CurrentProcessId().ok() != Some(t.pid as i32)
                || !item.CurrentIsEnabled().is_ok_and(|x| x.as_bool())
                || !item.CurrentIsPassword().is_ok_and(|x| !x.as_bool())
                || !item.CurrentIsOffscreen().is_ok_and(|x| !x.as_bool())
            {
                continue;
            }
            let role = item.CurrentControlType().map_err(|_| MISS)?;
            if role != UIA_DocumentControlTypeId && role != UIA_EditControlTypeId {
                continue;
            }
            let r = item.CurrentBoundingRectangle().map_err(|_| MISS)?;
            if r.left < bounds.left
                || r.top < bounds.top
                || r.right > bounds.right
                || r.bottom > bounds.bottom
                || r.right <= r.left
                || r.bottom <= r.top
            {
                continue;
            }
            out.push(BoxLabel {
                name: item.CurrentName().map_err(|_| MISS)?.to_string(),
                left: r.left - bounds.left,
                top: r.top - bounds.top,
                right: r.right - bounds.left,
                bottom: r.bottom - bounds.top,
            })
        }
    }
    Ok(out)
}
fn ocr(jpeg: &[u8], words: usize) -> windows::core::Result<Vec<BoxLabel>> {
    let stream = InMemoryRandomAccessStream::new()?;
    let writer = DataWriter::CreateDataWriter(&stream.GetOutputStreamAt(0)?)?;
    writer.WriteBytes(jpeg)?;
    writer.StoreAsync()?.get()?;
    stream.Seek(0)?;
    let decoder = BitmapDecoder::CreateAsync(&stream)?.get()?;
    let bitmap = decoder
        .GetSoftwareBitmapConvertedAsync(BitmapPixelFormat::Bgra8, BitmapAlphaMode::Ignore)?
        .get()?;
    let result = OcrEngine::TryCreateFromUserProfileLanguages()?
        .RecognizeAsync(&bitmap)?
        .get()?;
    let mut boxes = vec![];
    for line in result.Lines()? {
        let mut row = vec![];
        for word in line.Words()? {
            let r = word.BoundingRect()?;
            row.push(BoxLabel {
                name: word.Text()?.to_string(),
                left: r.X as i32,
                top: r.Y as i32,
                right: (r.X + r.Width) as i32,
                bottom: (r.Y + r.Height) as i32,
            });
        }
        for group in row.windows(words.max(1)) {
            let mut b = group[0].clone();
            for next in &group[1..] {
                b.name.push(' ');
                b.name.push_str(&next.name);
                b.left = b.left.min(next.left);
                b.top = b.top.min(next.top);
                b.right = b.right.max(next.right);
                b.bottom = b.bottom.max(next.bottom);
            }
            boxes.push(b)
        }
    }
    Ok(boxes)
}

#[derive(serde::Deserialize, Default)]
pub(super) struct Finder {
    pub key: String,
    pub effort: String,
    pub fast: bool,
}
impl Finder {
    pub(super) async fn find(
        &self,
        t: &Target,
        (w, h): (u32, u32),
        image: &[u8],
        name: &str,
        allow_model: bool,
    ) -> Result<Option<Point>, &'static str> {
        let target = t.clone();
        let bytes = image.to_vec();
        let text = name.trim().to_owned();
        let (exact, boxes) = tokio::task::spawn_blocking(move || {
            let _com = Apartment::start().map_err(|_| MISS)?;
            if !target.valid() {
                return Err(guard::STALE);
            }
            let controls = controls(&target, w, h)?;
            if matches!(
                text.to_ascii_lowercase().as_str(),
                "" | "editor" | "text area" | "document" | "the editor"
            ) {
                return if controls.len() == 1 {
                    Ok((Some(controls[0].center()), vec![]))
                } else {
                    Err(MISS)
                };
            }
            if let Some(hit) = unique(&controls, &text)? {
                return Ok((Some(hit), vec![]));
            }
            if text.chars().count() < 2 {
                return Err(MISS);
            }
            let labels = ocr(&bytes, text.split_whitespace().count())
                .map_err(|_| "Windows OCR is unavailable. Check installed language packs.")?;
            Ok((unique(&labels, &text)?, labels))
        })
        .await
        .map_err(|_| MISS)??;
        if exact.is_some() || !allow_model || self.key.is_empty() {
            return Ok(exact);
        }
        let reply = crate::ai::studio::locate(&self.key, name, image, &self.effort)
            .await
            .map_err(|_| "Local vision failed. Check Models and available memory.")?;
        let fast = self.fast
            && self.key.to_lowercase().contains("holo")
            && self.key.to_lowercase().contains("0.8b");
        let (x, y) = point(&reply, fast).ok_or(MISS)?;
        let raw = (
            (x * w as f64 / 1000.).min((w - 1) as f64) as i32,
            (y * h as f64 / 1000.).min((h - 1) as f64) as i32,
        );
        if let Some(b) = snap(raw, &boxes, t.dpi as f64 / 96.) {
            if !b.name.eq_ignore_ascii_case(name) {
                return Err(MISS);
            }
            return Ok(Some(b.center()));
        }
        Ok(Some(raw))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn seeded_ocr() {
        let Some(dir) = std::env::var_os("EDITR_OCR_FIXTURE") else {
            return;
        };
        let root = std::path::PathBuf::from(dir);
        let _com = Apartment::start().unwrap();
        let mut times = vec![];
        let mut hits = 0;
        let mut wrong = 0;
        let mut last = String::new();
        let mut found = vec![];
        let mut total = 0;
        for line in std::fs::read_to_string(root.join("targets.txt"))
            .unwrap()
            .lines()
        {
            let mut parts = line.split_whitespace();
            let frame = parts.next().unwrap();
            assert!(frame.bytes().all(|b| b.is_ascii_digit()));
            let target = parts.next().unwrap();
            let rect: Vec<i32> = parts.map(|v| v.parse().unwrap()).collect();
            if last != frame {
                let jpeg = std::fs::read(root.join(format!("{frame}.jpg"))).unwrap();
                let now = std::time::Instant::now();
                found = ocr(&jpeg, 1).unwrap();
                times.push(now.elapsed().as_millis());
                last = frame.to_string();
            }
            total += 1;
            if let Ok(Some((x, y))) = unique(&found, target) {
                if (rect[0]..rect[0] + rect[2]).contains(&x)
                    && (rect[1]..rect[1] + rect[3]).contains(&y)
                {
                    hits += 1
                } else {
                    wrong += 1
                }
            }
        }
        times.sort();
        assert_eq!(total, 500);
        println!(
            "OCR hits {hits}/{total}, wrong {wrong}, misses {}, median {}ms p95 {}ms",
            total - hits - wrong,
            times[times.len() / 2],
            times[times.len() * 95 / 100]
        );
        assert_eq!(wrong, 0);
        assert!(hits > 0);
    }
    #[test]
    fn strict_point_shapes_and_correction() {
        for raw in [
            r#"{"x":132, 207}"#,
            r#"{"y":207,"x":132}"#,
            "(132,207)",
            "[132,207]",
        ] {
            assert_eq!(point(raw, false), Some((132., 207.)));
            assert_eq!(point(raw, true), Some((155. / 1.08, 207.)));
        }
        assert_eq!(point("[300,999]", true), Some((300., 999.)));
        for raw in [
            "(NaN,3)",
            "[true,2]",
            "[[1,2],[3,4]]",
            "[1,2,3]",
            r#"{"x":1,"y":2,"z":3}"#,
            "(-1,8)",
            "x12 y27",
        ] {
            assert_eq!(point(raw, false), None)
        }
        for i in 0..1000 {
            assert_eq!(point(&format!("[{},{}]", i + 1001, i), true), None)
        }
    }
    #[test]
    fn unique_small_target_or_no_snap() {
        let make = |name: &str, left, right| BoxLabel {
            name: name.into(),
            left,
            top: 0,
            right,
            bottom: 20,
        };
        let labels = [make("A", 0, 100), make("B", 10, 30), make("B", 110, 130)];
        assert_eq!(snap((15, 10), &labels, 1.).unwrap().name, "B");
        assert!(snap((105, 10), &labels, 1.).is_none());
        assert!(snap((170, 10), &labels, 1.).is_none());
        assert_eq!(unique(&labels, "A"), Ok(Some((50, 10))));
        assert!(unique(&labels, "B").is_err());
    }
}
