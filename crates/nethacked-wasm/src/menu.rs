//! A menu window for the page: the keys, pages, letters and counts are the
//! engine's (`nethacked_agent::MenuWindow`); the page only draws and taps.

use nethacked_agent::{MenuItem, MenuMode, MenuStep, MenuWindow};
use serde_json::{json, Value};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct WasmMenu {
    window: MenuWindow,
}

fn step_json(step: MenuStep) -> String {
    match step {
        MenuStep::Continue => json!({ "step": "continue" }),
        MenuStep::Search => json!({ "step": "search" }),
        MenuStep::Done(answer) => json!({ "step": "done", "answer": answer }),
    }
    .to_string()
}

#[wasm_bindgen]
impl WasmMenu {
    /// `items` is the JSON of the prompt's rows, `mode` one of `One`, `Any`,
    /// `None`; `per_page` 0 puts every row on one page.
    #[wasm_bindgen(constructor)]
    pub fn new(items: &str, mode: &str, per_page: u32) -> Result<WasmMenu, JsValue> {
        let items: Vec<MenuItem> =
            serde_json::from_str(items).map_err(|e| JsValue::from_str(&e.to_string()))?;
        let mode = match mode {
            "One" => MenuMode::One,
            "Any" => MenuMode::Any,
            "None" => MenuMode::None,
            other => return Err(JsValue::from_str(&format!("unknown menu mode {other}"))),
        };
        Ok(Self {
            window: MenuWindow::new(items, mode, per_page as usize),
        })
    }

    /// One key (`Enter` and `Escape` by name); the step as JSON:
    /// `{"step": "continue" | "search" | "done", "answer": ..}`.
    pub fn key(&mut self, key: &str) -> String {
        let c = match key {
            "Enter" => '\n',
            "Escape" => '\x1b',
            k if k.chars().count() == 1 => k.chars().next().unwrap_or(' '),
            _ => return step_json(MenuStep::Continue),
        };
        step_json(self.window.key(c))
    }

    /// The line typed after a `search` step; empty for none or an escape.
    pub fn search(&mut self, text: &str) -> String {
        step_json(self.window.search((!text.is_empty()).then_some(text)))
    }

    /// What to draw: the page's row range, each row's letter and tick, the
    /// page label and the count typed so far.
    pub fn view(&self) -> String {
        let range = self.window.page_range();
        let rows: Vec<Value> = range
            .clone()
            .map(|r| json!({ "row": r, "letter": self.window.letter(r), "ticked": self.window.ticked(r) }))
            .collect();
        json!({
            "from": range.start,
            "to": range.end,
            "rows": rows,
            "label": self.window.page_label(),
            "count": self.window.typed_count(),
        })
        .to_string()
    }

    /// The window is laid out again for `per_page` rows to a page.
    #[wasm_bindgen(js_name = setPerPage)]
    pub fn set_per_page(&mut self, per_page: u32) {
        self.window.set_per_page(per_page as usize);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(n: usize) -> String {
        let items: Vec<Value> = (0..n)
            .map(|i| json!({ "text": format!("row {i}"), "keys": "a", "auto": true }))
            .collect();
        Value::Array(items).to_string()
    }

    #[test]
    fn letters_start_again_on_each_page_and_a_count_goes_with_the_pick() {
        let mut m = WasmMenu::new(&rows(30), "Any", 19).unwrap();
        let v: Value = serde_json::from_str(&m.view()).unwrap();
        assert_eq!(v["label"], json!([1, 2]));
        assert_eq!(v["rows"][0]["letter"], "a");
        m.key(">");
        let v: Value = serde_json::from_str(&m.view()).unwrap();
        assert_eq!(v["rows"][0]["row"], 19);
        assert_eq!(v["rows"][0]["letter"], "a");
        for k in ["3", "b"] {
            m.key(k);
        }
        let done: Value = serde_json::from_str(&m.key("Enter")).unwrap();
        assert_eq!(done["answer"], json!({ "MenuCounts": [[20, 3]] }));
        let esc: Value = serde_json::from_str(&m.key("Escape")).unwrap();
        assert_eq!(esc["answer"], "Cancel");
    }
}
