use crate::ui::Rect;

use super::Picker;
use super::tabs::{find_manager_tab_rects, find_tab_rects, lift_list_below_tabs};

fn lift_bottom(rect: Rect, floor: usize) -> Rect {
    if rect.bottom() != floor {
        return rect;
    }
    Rect {
        h: rect.h.saturating_sub(1),
        ..rect
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    TooSmall,
    Plain,
    Framed,
    Open,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    pub w: usize,
    pub h: usize,
    pub mode: Mode,
    pub header: Option<Rect>,
    pub search: Rect,
    pub scope: Rect,
    pub list: Rect,
    pub tabs: Option<[Rect; 3]>,
    pub details: Option<Rect>,
    pub message: Option<Rect>,
    pub footer: Rect,
}

impl Layout {
    pub fn list_area(&self) -> Rect {
        match self.mode {
            Mode::Framed => self.list.inner(),
            Mode::Plain | Mode::Open => self.list,
            Mode::TooSmall => Rect::default(),
        }
    }

    pub fn with_message_row(mut self) -> Layout {
        if self.mode == Mode::TooSmall {
            return self;
        }
        let floor = self.footer.y;
        self.list = lift_bottom(self.list, floor);
        self.details = self.details.map(|details| lift_bottom(details, floor));
        self.footer = Rect {
            y: floor.saturating_sub(1),
            h: self.footer.h + 1,
            ..self.footer
        };
        self.message = Some(self.find_message_row());
        self
    }

    fn find_message_row(&self) -> Rect {
        match self.mode {
            Mode::Framed => Rect {
                h: 1,
                ..self.footer.inner()
            },
            Mode::Open => Rect {
                y: self.footer.y + 1,
                h: 1,
                ..self.footer
            },
            _ => make_row_rect(self.footer.y, self.w),
        }
    }

    pub fn find_hints_row(&self) -> Rect {
        match self.mode {
            Mode::Framed => Rect {
                y: self.footer.bottom().saturating_sub(2),
                h: 1,
                ..self.footer.inner()
            },
            Mode::Open => Rect {
                y: self.footer.bottom() - 1,
                h: 1,
                ..self.footer
            },
            _ => make_row_rect(self.footer.bottom().saturating_sub(1), self.w),
        }
    }
}

pub fn compute_layout(
    has_message: bool,
    size: (usize, usize),
    has_chats: bool,
    is_folder_view: bool,
) -> Layout {
    let layout = layout_for_view(size.0, size.1, has_chats, is_folder_view);
    match has_message {
        true => layout.with_message_row(),
        false => layout,
    }
}

impl Picker {
    pub fn find_layout(&self, size: (usize, usize), has_chats: bool) -> Layout {
        let has_message = self.message.is_some();
        let has_no_tabs = self.is_folder_view || self.is_deleted_view;
        if !self.is_manager || size.0 < 40 || size.1 < 12 {
            return compute_layout(has_message, size, has_chats, has_no_tabs);
        }
        let shows_tabs = has_chats && !has_no_tabs && !self.is_selecting();
        let mut layout = build_open_layout(size.0, size.1, has_chats, shows_tabs);
        if let Some([_, _, saved_tabs]) = &mut layout.tabs
            && !self.has_saved_tabs
        {
            *saved_tabs = Rect::default();
        }
        match has_message {
            true => layout.with_message_row(),
            false => layout,
        }
    }
}

pub fn layout_for(w: usize, h: usize, has_chats: bool) -> Layout {
    layout_for_view(w, h, has_chats, false)
}

pub fn layout_for_view(w: usize, h: usize, has_chats: bool, is_folder_view: bool) -> Layout {
    if w < 20 || h < 6 {
        return build_too_small_layout(w, h);
    }
    if w < 40 || h < 12 {
        return build_plain_layout(w, h);
    }
    build_framed_layout(w, h, has_chats, has_chats && !is_folder_view)
}

fn make_row_rect(y: usize, w: usize) -> Rect {
    Rect { x: 0, y, w, h: 1 }
}

fn build_too_small_layout(w: usize, h: usize) -> Layout {
    Layout {
        w,
        h,
        mode: Mode::TooSmall,
        header: None,
        search: Rect::default(),
        scope: Rect::default(),
        list: Rect::default(),
        tabs: None,
        details: None,
        message: None,
        footer: Rect::default(),
    }
}

fn build_plain_layout(w: usize, h: usize) -> Layout {
    Layout {
        w,
        h,
        mode: Mode::Plain,
        header: None,
        search: make_row_rect(0, w),
        scope: make_row_rect(1, w),
        list: Rect {
            x: 0,
            y: 2,
            w,
            h: h - 3,
        },
        tabs: None,
        details: None,
        message: None,
        footer: make_row_rect(h - 1, w),
    }
}

fn build_framed_layout(w: usize, h: usize, has_chats: bool, shows_tabs: bool) -> Layout {
    let header = (h >= 30).then_some(Rect {
        x: 0,
        y: 0,
        w,
        h: 10,
    });
    let search = Rect {
        x: 0,
        y: header.map_or(0, |header| header.bottom()),
        w,
        h: 3,
    };
    let scope = make_row_rect(search.bottom(), w);
    let footer = Rect {
        x: 0,
        y: h - 3,
        w,
        h: 3,
    };
    let body = Rect {
        x: 0,
        y: scope.bottom(),
        w,
        h: footer.y - scope.bottom(),
    };
    let (list, details) = split_body(body, has_chats && h >= 16);
    let tabs = match shows_tabs {
        true => find_tab_rects(list),
        false => None,
    };
    let list = match tabs {
        Some(_) => lift_list_below_tabs(list),
        None => list,
    };
    Layout {
        w,
        h,
        mode: Mode::Framed,
        header,
        search,
        scope,
        list,
        tabs,
        details,
        message: None,
        footer,
    }
}

fn build_open_layout(w: usize, h: usize, has_chats: bool, shows_tabs: bool) -> Layout {
    let margin = if w >= 80 { 3 } else { 1 };
    let row = Rect {
        x: margin,
        y: 0,
        w: w - 2 * margin,
        h: 1,
    };
    let header = (h >= 30).then_some(Rect { y: 1, h: 8, ..row });
    let search = Rect {
        y: header.map_or(0, |header| header.bottom() + 1),
        h: 3,
        ..row
    };
    let scope = Rect {
        y: search.bottom(),
        ..row
    };
    let footer = Rect {
        y: h - 2,
        h: 2,
        ..row
    };
    let list_y = scope.bottom() + 2 + usize::from(h >= 34);
    let body = Rect {
        y: list_y,
        h: footer.y - list_y,
        ..row
    };
    let (list, details) = split_open_body(body, scope.bottom(), has_chats && h >= 16);
    Layout {
        w,
        h,
        mode: Mode::Open,
        header,
        search,
        scope,
        list,
        tabs: shows_tabs.then(|| find_manager_tab_rects(list.x + 3, scope.bottom())),
        details,
        message: None,
        footer,
    }
}

fn split_open_body(body: Rect, top: usize, has_details: bool) -> (Rect, Option<Rect>) {
    if !has_details {
        return (body, None);
    }
    if body.w >= 94 {
        let details_w = body.w * 36 / 100;
        let details = Rect {
            x: body.x + body.w - details_w,
            y: top,
            w: details_w,
            h: body.bottom() - top,
        };
        let list = Rect {
            w: body.w - details_w - 5,
            ..body
        };
        return (list, Some(details));
    }
    let details_h = body.h * 40 / 100;
    if details_h < 4 {
        return (body, None);
    }
    let list = Rect {
        h: body.h - details_h,
        ..body
    };
    let details = Rect {
        y: list.bottom() + 1,
        h: details_h - 1,
        ..body
    };
    (list, Some(details))
}

fn split_body(body: Rect, has_details: bool) -> (Rect, Option<Rect>) {
    if !has_details {
        return (body, None);
    }
    if body.w >= 100 {
        let details_w = body.w * 40 / 100;
        let list = Rect {
            w: body.w - details_w,
            ..body
        };
        let details = Rect {
            x: body.x + list.w,
            w: details_w,
            ..body
        };
        return (list, Some(details));
    }
    let details_h = body.h * 45 / 100;
    let list = Rect {
        h: body.h - details_h,
        ..body
    };
    let details = Rect {
        y: body.y + list.h,
        h: details_h,
        ..body
    };
    (list, Some(details))
}

pub fn find_first_visible_row(scroll: usize, selected: usize, rows: usize, total: usize) -> usize {
    if rows == 0 {
        return selected;
    }
    let lowest = (selected + 1).saturating_sub(rows);
    scroll
        .clamp(lowest, selected)
        .min(total.saturating_sub(rows).max(lowest))
}
