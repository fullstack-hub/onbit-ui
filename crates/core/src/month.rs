//! A composed month grid. Use Ui::calendar for the platform date picker.
use crate::{Action, Button, Icon, State, Style, Ui, forms::Date};

impl Ui {
    /// Render a Gregorian month. Paging never commits a date.
    pub fn month_grid<M, D>(
        &mut self,
        [x, y, w, h]: [i32; 4],
        month: Date,
        selected: Date,
        on_month: M,
        on_select: D,
    ) where
        M: Fn(&mut State, Date) + Clone + 'static,
        D: Fn(&mut State, Date) + Clone + 'static,
    {
        if w < 252 || h < 218 {
            return;
        }
        let first = Date::new(month.year(), month.month(), 1).unwrap();
        const MONTHS: [&str; 12] = [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ];
        self.text(
            [x + 8, y, w - 90, 32],
            format!("{} {}", MONTHS[month.month() as usize - 1], month.year()),
            Style::Heading,
        );
        for (dx, step, icon) in [(74, -1, Icon::ChevronLeft), (36, 1, Icon::ChevronRight)] {
            let next = first.shifted_month(step);
            if next != first && next >= Date::CALENDAR_MIN {
                let id = format!("month:{next}");
                self.label_action(
                    id.clone(),
                    if step < 0 {
                        "Previous month"
                    } else {
                        "Next month"
                    },
                );
                self.button(
                    [x + w - dx, y, 34, 32],
                    "",
                    Action::new({
                        let on_month = on_month.clone();
                        move |s| on_month(s, next)
                    })
                    .id(id),
                    Button::Plain,
                );
                self.icon([x + w - dx + 10, y + 9, 14, 14], icon, Style::Accent);
            }
        }
        for (col, label) in ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"]
            .into_iter()
            .enumerate()
        {
            let mid = x + ((col as i32 * 2 + 1) * w) / 14;
            self.text([mid - 9, y + 35, 26, 20], label, Style::Muted);
        }
        let days = Date::days_in_month(first.year(), first.month());
        let rows = i32::from((first.weekday() + days).div_ceil(7));
        for day in 1..=days {
            let date = Date::new(month.year(), month.month(), day).unwrap();
            let pos = i32::from(first.weekday() + day - 1);
            let mid = x + (2 * (pos % 7) + 1) * w / 14;
            let top = y + 56 + (pos / 7) * (h - 56) / rows;
            let height = (h - 56) / rows;
            let size = height.min(34).min(w / 7 - 2);
            let r = [mid - size / 2, top + (height - size) / 2, size, size];
            self.button(
                r,
                day.to_string(),
                Action::new({
                    let on_select = on_select.clone();
                    move |s| on_select(s, date)
                })
                .id(format!("day:{date}")),
                if date == selected {
                    Button::Selected
                } else {
                    Button::Plain
                },
            );
        }
    }
}

#[test]
fn leap_and_boundary_months() {
    for (year, month, days, nav) in [
        (2024, 2, 29, 2),
        (2100, 2, 28, 2),
        (1753, 1, 31, 1),
        (9999, 12, 31, 1),
        (2026, 3, 31, 2),
    ] {
        let mut ui = Ui::default();
        let date = Date::new(year, month, 1).unwrap();
        ui.month_grid([0, 0, 300, 238], date, date, |_, _| {}, |_, _| {});
        assert_eq!(
            ui.items
                .iter()
                .filter(|it| it.action.starts_with("day:"))
                .count(),
            days
        );
        assert_eq!(
            ui.items
                .iter()
                .filter(|it| it.action.starts_with("month:"))
                .count(),
            nav
        );
        assert!(ui.items.iter().all(|it| it.rect[1] + it.rect[3] <= 238));
    }
}
