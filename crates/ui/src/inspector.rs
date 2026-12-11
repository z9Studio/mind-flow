//! Right-hand node inspector: name, colour, priority and note of the selected topic.

use app_core::{MAX_STYLE, Status, TopicId, format_day, parse_day};
use gpui::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui::prelude::*;
use gpui::{Context, Entity, Subscription, Window, div, px};
use rust_i18n::t;

use crate::mindmap_view::MindMapView;
use crate::studio::{ACCENT, BRANCHES, PRIORITY, hex, line, muted, panel, text};

/// Input widgets plus the topic/revision they were last filled from.
pub(crate) struct Inspector {
    name: Entity<InputState>,
    note: Entity<TextareaState>,
    assignee: Entity<InputState>,
    tags: Entity<InputState>,
    start: Entity<InputState>,
    due: Entity<InputState>,
    synced: Option<(TopicId, u64)>,
    _subs: Vec<Subscription>,
}

impl Inspector {
    /// Forgets what the fields were filled from, e.g. after the whole map was replaced.
    pub(crate) fn reset(&mut self) {
        self.synced = None;
    }

    pub(crate) fn new(window: &mut Window, cx: &mut Context<'_, MindMapView>) -> Self {
        let name = cx.new(|cx| InputState::new(window, cx));
        let note = cx.new(|cx| TextareaState::new(window, cx));
        let assignee = cx.new(|cx| InputState::new(window, cx));
        let tags = cx.new(|cx| InputState::new(window, cx).placeholder(t!("inspector.tags_hint")));
        let date_input = |window: &mut Window, cx: &mut Context<'_, MindMapView>| {
            cx.new(|cx| InputState::new(window, cx).placeholder(t!("inspector.date_hint")))
        };
        let start = date_input(window, cx);
        let due = date_input(window, cx);
        let on_start = cx.subscribe_in(&start, window, commit_on_enter_or_blur);
        let on_due = cx.subscribe_in(&due, window, commit_on_enter_or_blur);
        let on_assignee = cx.subscribe_in(&assignee, window, commit_on_enter_or_blur);
        let on_tags = cx.subscribe_in(&tags, window, commit_on_enter_or_blur);
        let on_name = cx.subscribe_in(&name, window, |this, _, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                this.commit_inspector(cx);
            }
        });
        let on_note = cx.subscribe_in(&note, window, |this, _, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::Blur) {
                this.commit_inspector(cx);
            }
        });
        Self {
            name,
            note,
            assignee,
            tags,
            start,
            due,
            synced: None,
            _subs: vec![on_name, on_note, on_assignee, on_tags, on_start, on_due],
        }
    }
}

fn commit_on_enter_or_blur(
    this: &mut MindMapView,
    _: &Entity<InputState>,
    event: &InputEvent,
    _: &mut Window,
    cx: &mut Context<'_, MindMapView>,
) {
    if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
        this.commit_inspector(cx);
    }
}

fn label(text: String) -> impl IntoElement {
    div().text_size(px(11.0)).text_color(muted()).child(text)
}

impl MindMapView {
    /// Moves keyboard focus to the Tags or Note field (toolbar "Tag" / "Note").
    pub(crate) fn focus_field(
        &mut self,
        tags: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.sync_inspector(window, cx);
        if tags {
            self.inspector.tags.update(cx, |s, cx| s.focus(window, cx));
        } else {
            self.inspector.note.update(cx, |s, cx| s.focus(window, cx));
        }
    }

    /// Writes the inspector fields back to the topic they were filled from.
    /// Targets the synced topic, not the selection, because blur fires after a click moved it.
    pub(crate) fn commit_inspector(&mut self, cx: &mut Context<'_, Self>) {
        let Some((id, _)) = self.inspector.synced else {
            return;
        };
        let name = self.inspector.name.read(cx).value().to_string();
        let note = self.inspector.note.read(cx).value().to_string();
        let assignee = self.inspector.assignee.read(cx).value().to_string();
        let tags = self.inspector.tags.read(cx).value().to_string();
        let (start, due) = (
            self.inspector.start.read(cx).value().to_string(),
            self.inspector.due.read(cx).value().to_string(),
        );
        let Some(topic) = self.editor.map().get(id) else {
            return;
        };
        let (rename, renote) = (
            topic.title != name.trim() && !name.trim().is_empty(),
            topic.note != note,
        );
        let reassign = topic.assignee != assignee.trim();
        let retag = topic.tags.join(", ") != tags.trim();
        // Blank clears a date; anything else must parse, otherwise nothing is changed.
        let day = |text: &str| (!text.trim().is_empty()).then(|| parse_day(text));
        let dates = match (day(&start), day(&due)) {
            (Some(None), _) | (_, Some(None)) => Err(()),
            (s, e) => Ok((s.flatten(), e.flatten())),
        };
        let redate = dates.is_ok_and(|d| d != (topic.start, topic.end));
        let prev = self.editor.selection();
        self.editor.select(id);
        if rename {
            Self::report(self.editor.rename_selected(&name));
        }
        if renote {
            Self::report(self.editor.set_note(&note));
        }
        if reassign {
            Self::report(self.editor.set_assignee(&assignee));
        }
        if retag {
            Self::report(self.editor.set_tags(&tags));
        }
        if redate || dates.is_err() {
            let result = dates
                .map_err(|()| app_core::CoreError::Validation("bad date".to_owned()))
                .and_then(|(s, e)| self.editor.set_dates(s, e));
            if result.is_err() {
                self.say(t!("timeline.bad_date").into_owned(), cx);
            }
        }
        self.editor.restore_selection(&prev);
        if rename || renote || reassign || retag || redate {
            cx.notify();
        }
    }

    fn sync_inspector(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let key = (self.editor.selected(), self.editor.revision());
        if self.inspector.synced == Some(key) {
            return;
        }
        if self.inspector.synced.is_some_and(|(id, _)| id != key.0) {
            self.commit_inspector(cx);
        }
        let key = (self.editor.selected(), self.editor.revision());
        let Some(topic) = self.editor.map().get(key.0) else {
            return;
        };
        let (title, note) = (topic.title.clone(), topic.note.clone());
        let (assignee, tags) = (topic.assignee.clone(), topic.tags.join(", "));
        let (start, due) = (
            topic.start.map_or_default(format_day),
            topic.end.map_or_default(format_day),
        );
        self.inspector
            .name
            .update(cx, |s, cx| s.set_value(title, window, cx));
        self.inspector
            .note
            .update(cx, |s, cx| s.set_value(note, window, cx));
        self.inspector
            .assignee
            .update(cx, |s, cx| s.set_value(assignee, window, cx));
        self.inspector
            .tags
            .update(cx, |s, cx| s.set_value(tags, window, cx));
        self.inspector
            .start
            .update(cx, |s, cx| s.set_value(start, window, cx));
        self.inspector
            .due
            .update(cx, |s, cx| s.set_value(due, window, cx));
        self.inspector.synced = Some(key);
    }

    pub(crate) fn inspector_panel(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> impl IntoElement {
        self.sync_inspector(window, cx);
        let sel = self.editor.selected();
        let (color, priority, kids, status, style) = self
            .editor
            .map()
            .get(sel)
            .map_or((None, None, 0, None, 0), |t| {
                (t.color, t.priority, t.children.len(), t.status, t.style)
            });
        let status_btn = |i: usize, st: Option<Status>, label: String, c: u32| {
            let on = status == st;
            let c = hex(c);
            div()
                .id(("status", i))
                .flex_1()
                .py_1()
                .rounded_md()
                .text_center()
                .text_size(px(11.0))
                .cursor_pointer()
                .border_1()
                .border_color(if on { c } else { line() })
                .text_color(if on { c } else { muted() })
                .bg(if on {
                    c.opacity(0.16)
                } else {
                    gpui::transparent_black()
                })
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    Self::report(this.editor.set_status(if on { None } else { st }));
                    cx.notify();
                }))
        };
        let statuses = div()
            .flex()
            .gap_1p5()
            .child(status_btn(
                0,
                Some(Status::Todo),
                t!("inspector.todo").into_owned(),
                0x008a_90a2,
            ))
            .child(status_btn(
                1,
                Some(Status::InProgress),
                t!("inspector.progress").into_owned(),
                0x00e3_ab3e,
            ))
            .child(status_btn(
                2,
                Some(Status::Done),
                t!("inspector.done").into_owned(),
                0x0041_c183,
            ));
        // Four style presets, drawn as tiny previews of the node look they apply.
        let presets = (0u8..=MAX_STYLE).map(|i| {
            let on = style == i;
            let c = hex(ACCENT);
            let (bd, bgc) = match i {
                1 => (c, c.opacity(0.18)),
                2 => (c, c.opacity(0.85)),
                3 => (gpui::transparent_black(), c.opacity(0.25)),
                _ => (c.opacity(0.8), c.opacity(0.08)),
            };
            div()
                .id(("preset", usize::from(i)))
                .flex_1()
                .h(px(40.0))
                .rounded_lg()
                .cursor_pointer()
                .flex()
                .items_center()
                .justify_center()
                .border_1()
                .border_color(if on { text() } else { line() })
                .child(
                    div()
                        .w(px(30.0))
                        .h(px(16.0))
                        .rounded_md()
                        .border_1()
                        .border_color(bd)
                        .bg(bgc),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    Self::report(this.editor.set_style(i));
                    cx.notify();
                }))
        });
        let swatches = BRANCHES.iter().enumerate().map(|(i, &c)| {
            let on = color == u8::try_from(i).ok();
            div()
                .id(("swatch", i))
                .size(px(22.0))
                .rounded_full()
                .cursor_pointer()
                .bg(hex(c))
                .border_2()
                .border_color(if on { text() } else { panel() })
                .on_click(cx.listener(move |this, _, _, cx| {
                    let pick = u8::try_from(i)
                        .ok()
                        .filter(|p| Some(*p) != this.editor.map().get(sel).and_then(|t| t.color));
                    Self::report(this.editor.set_color(pick));
                    cx.notify();
                }))
        });
        let chips = (0u8..4).map(|p| {
            let on = priority == Some(p);
            let c = hex(PRIORITY[usize::from(p)]);
            div()
                .id(("prio", usize::from(p)))
                .px_2()
                .py_0p5()
                .rounded_md()
                .text_size(px(11.0))
                .cursor_pointer()
                .border_1()
                .border_color(if on { c } else { line() })
                .text_color(if on { c } else { muted() })
                .bg(if on {
                    c.opacity(0.16)
                } else {
                    gpui::transparent_black()
                })
                .child(format!("P{p}"))
                .on_click(cx.listener(move |this, _, _, cx| {
                    Self::report(this.editor.set_priority(if on { None } else { Some(p) }));
                    cx.notify();
                }))
        });

        div()
            .id("inspector")
            .w(px(280.0))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .gap_4()
            .p_4()
            .overflow_y_scroll()
            .bg(panel())
            .border_l_1()
            .border_color(line())
            .text_color(text())
            .child(
                div()
                    .text_sm()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(t!("inspector.title").into_owned()),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(label(t!("inspector.name").into_owned()))
                    .child(Input::new(&self.inspector.name)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(label(t!("inspector.status").into_owned()))
                    .child(statuses),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(label(t!("inspector.assignee").into_owned()))
                    .child(Input::new(&self.inspector.assignee)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(label(t!("inspector.tags").into_owned()))
                    .child(Input::new(&self.inspector.tags)),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .child(label(t!("inspector.start").into_owned()))
                            .child(Input::new(&self.inspector.start)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .child(label(t!("inspector.due").into_owned()))
                            .child(Input::new(&self.inspector.due)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(label(t!("inspector.color").into_owned()))
                    .child(div().flex().gap_2().children(swatches)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(label(t!("inspector.priority").into_owned()))
                    .child(div().flex().gap_1p5().children(chips)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(label(t!("inspector.presets").into_owned()))
                    .child(div().flex().gap_1p5().children(presets)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(label(t!("inspector.note").into_owned()))
                    .child(Textarea::new(&self.inspector.note).h(px(150.0))),
            )
            .child(label(t!("inspector.children", count = kids).into_owned()))
    }
}
