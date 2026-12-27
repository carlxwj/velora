//! Reporting a server, a message or a profile to Discord's Trust & Safety,
//! with the questions Discord's own clients ask: `GET /reporting/menu/{type}`
//! sends them as a small tree of pages, and `POST /reporting/{type}` files the
//! answers. Nothing is sent before the last "Submit".

use super::guild_menu::{dialog, footer, paint_check, primary, radio_row, secondary};
use crate::app::Velora;
use crate::style::{medium, Theme};
use discord::model::Id;
use eframe::egui::{self, pos2, vec2, Align2, FontId, Rect, RichText, Sense, Ui};
use reqwest::Method;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

const MENU: &str = "report:menu";
const SEND: &str = "report:send";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    Guild(Id),
    Message { channel: Id, message: Id, author: Id },
    User(Id),
}

impl Target {
    fn kind(self) -> &'static str {
        match self {
            Target::Guild(_) => "guild",
            Target::Message { .. } => "message",
            Target::User(_) => "user",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Target::Guild(_) => "Report Server",
            Target::Message { .. } => "Report Message",
            Target::User(_) => "Report User Profile",
        }
    }

    /// Who the menu's "block" and "ignore" are about.
    fn user(self) -> Option<Id> {
        match self {
            Target::Guild(_) => None,
            Target::Message { author, .. } => Some(author),
            Target::User(user) => Some(user),
        }
    }
}

/// The report being filled in.
#[derive(Clone, Debug)]
pub struct Report {
    target: Target,
    /// The pages gone through (their ids), the one on screen last.
    path: Vec<String>,
    /// What's picked or typed, by the element's name.
    answers: BTreeMap<String, Vec<String>>,
    sent: bool,
}

/// An id or a value of the menu as text: Discord sends numbers and strings.
fn text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        v => v.to_string(),
    }
}

fn node<'a>(menu: &'a Value, id: &str) -> Option<&'a Value> {
    menu["nodes"].get(id)
}

fn elements(node: &Value) -> &[Value] {
    node["elements"].as_array().map_or(&[], Vec::as_slice)
}

/// Whether the page's "Next" or "Submit" may be pressed.
fn answered(node: &Value, answers: &BTreeMap<String, Vec<String>>) -> bool {
    node["is_multi_select_required"].as_bool() != Some(true)
        || elements(node).iter().filter(|e| e["type"] == "checkbox").all(|e| answers.get(&text(&e["name"])).is_some_and(|a| !a.is_empty()))
}

/// What `POST /reporting/{type}` takes. Only the answers of the pages gone
/// through are in it: going back and choosing another way leaves the rest out.
fn submission(menu: &Value, report: &Report) -> Value {
    let mut given = Map::new();
    for e in report.path.iter().filter_map(|id| node(menu, id)).flat_map(elements) {
        let name = text(&e["name"]);
        if let Some(a) = report.answers.get(&name).filter(|a| e["should_submit_data"].as_bool() != Some(false) && a.iter().any(|s| !s.trim().is_empty())) {
            given.insert(name, json!(a));
        }
    }
    let mut body = json!({
        "version": menu["version"],
        "variant": menu["variant"],
        "name": menu["name"],
        "language": menu["language"].as_str().unwrap_or("en"),
        "breadcrumbs": report.path.iter().filter_map(|id| id.parse::<u64>().ok()).collect::<Vec<_>>(),
        "elements": given,
    });
    match report.target {
        Target::Guild(guild) => body["guild_id"] = json!(guild.to_string()),
        Target::Message { channel, message, .. } => {
            body["channel_id"] = json!(channel.to_string());
            body["message_id"] = json!(message.to_string());
        }
        Target::User(user) => body["reported_user_id"] = json!(user.to_string()),
    }
    body
}

/// Discord's menu texts carry a little markdown: links keep their words, and
/// bold loses its asterisks.
fn plain(s: &str) -> String {
    let (mut out, mut rest) = (String::new(), s);
    while let Some((before, words, after)) = rest.find("](").and_then(|mid| {
        let open = rest[..mid].rfind('[')?;
        let end = mid + rest[mid..].find(')')?;
        Some((&rest[..open], &rest[open + 1..mid], &rest[end + 1..]))
    }) {
        out.push_str(before);
        out.push_str(words);
        rest = after;
    }
    out.push_str(rest);
    out.replace("**", "")
}

/// Where a text that is one link as a whole leads.
fn whole_link(s: &str) -> Option<&str> {
    let (_, url) = s.trim().strip_prefix('[')?.strip_suffix(')')?.split_once("](")?;
    (url.starts_with("https://") && !url.contains(')')).then_some(url)
}

fn paragraph(ui: &mut Ui, t: &Theme, s: &str) {
    if let Some(url) = whole_link(s) {
        if ui.link(RichText::new(plain(s)).size(14.0)).on_hover_text(url).clicked() {
            ui.ctx().open_url(egui::OpenUrl::new_tab(url));
        }
        ui.add_space(8.0);
    } else if !s.trim().is_empty() {
        ui.add(egui::Label::new(RichText::new(plain(s)).size(14.0).color(t.text_normal)).wrap());
        ui.add_space(8.0);
    }
}

/// What was pressed on a page.
enum Press {
    Go(String),
    Back,
    Submit,
    Close,
    Retry,
    Block,
    Ignore,
    Leave,
}

impl Velora {
    pub fn open_report(&mut self, target: Target) {
        self.api(MENU, Method::GET, format!("/reporting/menu/{}", target.kind()), None);
        self.api_take(SEND);
        self.report = Some(Report { target, path: Vec::new(), answers: BTreeMap::new(), sent: false });
    }

    /// The report dialog, while open.
    pub fn report_ui(&mut self, ctx: &egui::Context) {
        let Some(mut report) = self.report.take() else { return };
        let t = self.theme.clone();
        let menu = match self.api_result(MENU) {
            Some(Ok(v)) => Some(v.clone()),
            _ => None,
        };
        if let Some(menu) = &menu {
            if report.path.is_empty() {
                report.path.push(text(&menu["root_node_id"]));
            }
            match self.api_take(SEND) {
                Some(Ok(_)) => {
                    report.sent = true;
                    report.path = vec![text(&menu["success_node_id"])];
                }
                Some(Err(e)) => self.left_to_discord(&e, "Couldn't send your report: {error}", "send your report"),
                None => {}
            }
        }
        let error = match self.api_result(MENU) {
            Some(Err(e)) => Some(e.clone()),
            _ => None,
        };
        let page = menu.as_ref().and_then(|m| node(m, report.path.last()?)).cloned();
        let busy = self.api_busy(SEND);
        let mut press = None;
        let header = page.as_ref().map(|p| plain(&text(&p["header"]))).filter(|h| !h.is_empty());
        let sub = page.as_ref().map(|p| plain(&text(&p["subheader"]))).filter(|h| !h.is_empty());
        let closed = dialog(ctx, &t, header.as_deref().unwrap_or(report.target.title()), sub.as_deref(), 440.0, |ui| {
            let Some(page) = &page else {
                match (&error, &menu) {
                    (None, None) => super::chat_placeholder::text_rows(ui, 1, t.text_normal, 4),
                    _ => {
                        let why = error.as_deref().unwrap_or_default();
                        ui.label(RichText::new(crate::i18n::trf("Couldn't load Discord's report form. {error}", &[("error", &why)])).size(14.0).color(t.text_muted));
                        ui.add_space(18.0);
                        footer(ui, |ui| {
                            if primary(ui, &t, "Try again").clicked() {
                                press = Some(Press::Retry);
                            }
                        });
                    }
                }
                return;
            };
            let room = (ctx.screen_rect().height() - 280.0).max(160.0);
            super::scroll::vertical().id_salt(("report", report.path.len())).max_height(room).show(ui, |ui| {
                paragraph(ui, &t, &text(&page["info"]));
                for e in elements(page) {
                    if let Some(p) = element(ui, &t, e, &mut report) {
                        press = Some(p);
                    }
                }
                for child in page["children"].as_array().into_iter().flatten() {
                    if choice_row(ui, &t, &plain(&text(&child[0]))) {
                        press = Some(Press::Go(text(&child[1])));
                    }
                }
            });
            ui.add_space(18.0);
            let button = text(&page["button"]["type"]);
            let auto = page["is_auto_submit"].as_bool() == Some(true) && !report.sent;
            let ready = answered(page, &report.answers) && !busy;
            footer(ui, |ui| {
                let (label, does) = match button.as_str() {
                    // (A page Discord would send by itself waits for a press here.)
                    _ if auto => ("Submit", Press::Submit),
                    "submit" if !report.sent => ("Submit", Press::Submit),
                    "next" => ("Next", Press::Go(text(&page["button"]["target"]))),
                    "done" => ("Done", Press::Close),
                    _ if report.sent => ("Done", Press::Close),
                    _ => ("Cancel", Press::Close),
                };
                if label == "Cancel" {
                    if secondary(ui, &t, label).clicked() {
                        press = Some(does);
                    }
                } else if ui.add_enabled_ui(ready, |ui| primary(ui, &t, label).clicked()).inner {
                    press = Some(does);
                }
                if report.path.len() > 1 && !report.sent && !busy && secondary(ui, &t, "Back").clicked() {
                    press = Some(Press::Back);
                }
            });
        });
        let mut keep = !closed;
        match press {
            Some(Press::Go(id)) => report.path.push(id),
            Some(Press::Back) => {
                report.path.pop();
            }
            Some(Press::Submit) => {
                if let Some(menu) = &menu {
                    self.api(SEND, Method::POST, format!("/reporting/{}", report.target.kind()), Some(submission(menu, &report)));
                }
            }
            Some(Press::Retry) => return self.open_report(report.target),
            Some(Press::Close) => keep = false,
            Some(Press::Block) => {
                if let Some(user) = report.target.user() {
                    self.set_blocked(user, true);
                }
            }
            Some(Press::Ignore) => {
                if let Some(user) = report.target.user() {
                    self.backend.send(crate::backend::Command::Ignore { user, on: true });
                }
            }
            Some(Press::Leave) => {
                if let Target::Guild(guild) = report.target {
                    self.server_dialog = Some(crate::features::ServerDialog::LeaveServer { guild });
                    keep = false;
                }
            }
            None => {}
        }
        if keep {
            self.report = Some(report);
        }
    }
}

/// A page's answer that leads to another page: its words and a chevron.
fn choice_row(ui: &mut Ui, t: &Theme, label: &str) -> bool {
    let font = medium(15.0);
    let g = ui.painter().layout(label.to_owned(), font, t.header_primary, ui.available_width() - 48.0);
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), g.size().y + 24.0), Sense::click());
    ui.painter().rect_filled(r, 8.0, if resp.hovered() { t.bg_hover } else { crate::style::overlay(0.05) });
    ui.painter().galley(pos2(r.left() + 12.0, r.center().y - g.size().y / 2.0), g, t.header_primary);
    ui.painter().text(pos2(r.right() - 16.0, r.center().y), Align2::CENTER_CENTER, crate::style::icon::CHEVRON_SMALL_RIGHT, crate::style::icon_font(14.0), t.interactive_normal);
    ui.add_space(6.0);
    super::a11y(&resp, egui::WidgetType::Button, label);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// One element of a page. (Previews of what's reported aren't drawn: it was
/// just clicked.)
fn element(ui: &mut Ui, t: &Theme, e: &Value, report: &mut Report) -> Option<Press> {
    let (name, data) = (text(&e["name"]), &e["data"]);
    match e["type"].as_str().unwrap_or_default() {
        "checkbox" => {
            let picked = report.answers.entry(name).or_default();
            for option in data.as_array().into_iter().flatten() {
                let (value, label) = (text(&option[0]), plain(&text(&option[1])));
                let on = picked.contains(&value);
                let g = ui.painter().layout(label.clone(), FontId::proportional(15.0), t.header_primary, ui.available_width() - 44.0);
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), g.size().y + 20.0), Sense::click());
                if resp.hovered() {
                    ui.painter().rect_filled(r, 6.0, t.bg_hover);
                }
                paint_check(ui, t, Rect::from_center_size(pos2(r.left() + 16.0, r.center().y), vec2(20.0, 20.0)), on);
                ui.painter().galley(pos2(r.left() + 36.0, r.center().y - g.size().y / 2.0), g, t.header_primary);
                super::a11y(&resp, egui::WidgetType::Checkbox, &label);
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    if on {
                        picked.retain(|v| *v != value);
                    } else {
                        picked.push(value);
                    }
                }
            }
        }
        "dropdown" => {
            paragraph(ui, t, &text(&data["title"]));
            let picked = report.answers.entry(name).or_default();
            for option in data["options"].as_array().into_iter().flatten() {
                let value = text(&option["value"]);
                if radio_row(ui, t, &text(&option["label"]), picked.contains(&value)) {
                    *picked = vec![value];
                }
            }
        }
        "free_text" => {
            paragraph(ui, t, &text(&data["title"]));
            paragraph(ui, t, &text(&data["subtitle"]));
            let id = egui::Id::new(("report_text", &name));
            let typed = report.answers.entry(name).or_insert_with(|| vec![String::new()]);
            let max = data["character_limit"].as_u64().unwrap_or(1000) as usize;
            super::guild_pages::form_input(ui, t, &mut typed[0], &text(&data["placeholder"]), max, id, data["rows"].as_u64().unwrap_or(1) > 1);
            ui.add_space(8.0);
        }
        "text" => {
            ui.label(RichText::new(plain(&text(&data["header"]))).font(medium(15.0)).color(t.header_primary));
            paragraph(ui, t, &text(&data["body"]));
        }
        "external_link" => {
            let url = text(&data["url"]);
            if url.starts_with("https://") && ui.link(RichText::new(plain(&text(&data["link_text"]))).size(14.0)).on_hover_text(&url).clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(url));
            }
            paragraph(ui, t, &text(&data["link_description"]));
        }
        "block_users" if report.target.user().is_some() => return secondary(ui, t, "Block").clicked().then_some(Press::Block),
        "ignore_users" if report.target.user().is_some() => return secondary(ui, t, "Ignore").clicked().then_some(Press::Ignore),
        "leave_guild" if matches!(report.target, Target::Guild(_)) => return secondary(ui, t, "Leave Server").clicked().then_some(Press::Leave),
        _ => {}
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn menu() -> Value {
        json!({
            "name": "guild", "version": "1.0", "variant": "5", "root_node_id": 1, "success_node_id": 9,
            "nodes": {
                "1": { "id": 1, "children": [["Spam", 2], ["Other", 3]], "elements": [] },
                "2": { "id": 2, "is_multi_select_required": true, "elements": [{ "name": "what", "type": "checkbox", "data": [["a", "A"]], "should_submit_data": true }] },
                "3": { "id": 3, "elements": [{ "name": "why", "type": "free_text", "data": {}, "should_submit_data": true }] },
            }
        })
    }

    #[test]
    fn a_report_holds_only_the_way_that_was_taken() {
        let menu = menu();
        let mut report = Report { target: Target::Guild(Id(7)), path: vec!["1".into(), "2".into()], answers: BTreeMap::new(), sent: false };
        assert!(!answered(node(&menu, "2").unwrap(), &report.answers));
        report.answers.insert("what".into(), vec!["a".into()]);
        report.answers.insert("why".into(), vec!["left behind".into()]);
        assert!(answered(node(&menu, "2").unwrap(), &report.answers));
        let body = submission(&menu, &report);
        assert_eq!(body["breadcrumbs"], json!([1, 2]));
        assert_eq!(body["elements"], json!({ "what": ["a"] }));
        assert_eq!((body["guild_id"].as_str(), body["variant"].as_str(), body["language"].as_str()), (Some("7"), Some("5"), Some("en")));
        // An empty text isn't an answer.
        report.path = vec!["1".into(), "3".into()];
        report.answers.insert("why".into(), vec!["  ".into()]);
        assert_eq!(submission(&menu, &report)["elements"], json!({}));
    }

    #[test]
    fn menu_texts_lose_their_markdown() {
        assert_eq!(plain("Read our [rules](https://discord.com/x) and [terms](https://y), **now**"), "Read our rules and terms, now");
        assert_eq!(whole_link(" [More](https://discord.com/x) "), Some("https://discord.com/x"));
        assert_eq!((whole_link("See [a](https://b) or [c](https://d)"), whole_link("[a](https://b) or [c](https://d)"), whole_link("[a](file://b)")), (None, None, None));
        assert_eq!(plain("a [b] c"), "a [b] c");
        assert_eq!(plain("broken ](x"), "broken ](x");
    }
}
