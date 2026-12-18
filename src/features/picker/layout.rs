#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

impl Rect {
    pub fn inner(&self) -> Rect {
        Rect {
            x: self.x + 1,
            y: self.y + 1,
            w: self.w.saturating_sub(2),
            h: self.h.saturating_sub(2),
        }
    }

    pub fn bottom(&self) -> usize {
        self.y + self.h
    }

    pub fn contains(&self, col: usize, row: usize) -> bool {
        (self.x..self.x + self.w).contains(&col) && (self.y..self.bottom()).contains(&row)
    }

    fn lift_bottom_from(self, floor: usize) -> Rect {
        if self.bottom() != floor {
            return self;
        }
        Rect {
            h: self.h.saturating_sub(1),
            ..self
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    TooSmall,
    Plain,
    Framed,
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
    pub details: Option<Rect>,
    pub message: Option<Rect>,
    pub footer: Rect,
}

impl Layout {
    pub fn list_area(&self) -> Rect {
        match self.mode {
            Mode::Framed => self.list.inner(),
            Mode::Plain => self.list,
            Mode::TooSmall => Rect::default(),
        }
    }

    pub fn with_message_row(mut self) -> Layout {
        if self.mode == Mode::TooSmall {
            return self;
        }
        let floor = self.footer.y;
        self.list = self.list.lift_bottom_from(floor);
        self.details = self.details.map(|details| details.lift_bottom_from(floor));
        self.message = Some(Rect {
            x: 0,
            y: floor.saturating_sub(1),
            w: self.w,
            h: 1,
        });
        self
    }
}

pub fn layout_for(w: usize, h: usize, has_chats: bool) -> Layout {
    if w < 20 || h < 6 {
        return build_too_small_layout(w, h);
    }
    if w < 40 || h < 10 {
        return build_plain_layout(w, h);
    }
    build_framed_layout(w, h, has_chats)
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
        details: None,
        message: None,
        footer: make_row_rect(h - 1, w),
    }
}

fn build_framed_layout(w: usize, h: usize, has_chats: bool) -> Layout {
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
    let footer = make_row_rect(h - 1, w);
    let body = Rect {
        x: 0,
        y: scope.bottom(),
        w,
        h: footer.y - scope.bottom(),
    };
    let (list, details) = split_body(body, has_chats && h >= 16);
    Layout {
        w,
        h,
        mode: Mode::Framed,
        header,
        search,
        scope,
        list,
        details,
        message: None,
        footer,
    }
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
