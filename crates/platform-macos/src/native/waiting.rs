//! The list of the waiting links in the picker: a check box for each, one for
//! all of them, and the buttons below. It stays the same list while links
//! come and go, so that neither the place in it nor the cursor of the screen
//! reader is lost.

use objc2::rc::Retained;
use objc2::{MainThreadMarker, sel};
#[cfg(feature = "probe")]
use objc2_app_kit::NSScrollView;
use objc2_app_kit::{
    NSAccessibility as _, NSBox, NSBoxType, NSButton, NSCellImagePosition,
    NSControlStateValueMixed, NSControlStateValueOff, NSControlStateValueOn, NSFont,
    NSLayoutAttribute, NSLayoutConstraint, NSLayoutConstraintOrientation, NSLineBreakMode,
    NSStackView, NSTextField, NSUserInterfaceItemIdentification as _,
    NSUserInterfaceLayoutOrientation,
};
use viareto_ui_model::{Button, Check, Key, Spot, Waiting, WaitingLink};

use super::picker::{KeyPanel, small, stack};
use super::{form, text};

/// So many links show at once. The half says that there are more.
const MOST: f64 = 6.5;
/// So many always show, on the smallest screen too.
const LEAST: f64 = 2.0;
const COLUMN: NSUserInterfaceLayoutOrientation = NSUserInterfaceLayoutOrientation::Vertical;
const ROW: NSUserInterfaceLayoutOrientation = NSUserInterfaceLayoutOrientation::Horizontal;

struct Line {
    key: Key,
    row: Retained<NSStackView>,
    check: Retained<NSButton>,
    detail: Retained<NSTextField>,
}

pub struct Links {
    pub view: Retained<NSStackView>,
    all: Retained<NSButton>,
    #[cfg(feature = "probe")]
    scroll: Retained<NSScrollView>,
    rows: Retained<NSStackView>,
    height: Retained<NSLayoutConstraint>,
    lines: Vec<Line>,
    buttons: Vec<Retained<NSButton>>,
}

impl Links {
    pub fn new(panel: &KeyPanel, waiting: &Waiting, width: f64, mtm: MainThreadMarker) -> Links {
        let view = stack(COLUMN, 6.0, mtm);
        view.setAlignment(NSLayoutAttribute::Leading);
        view.widthAnchor()
            .constraintEqualToConstant(width)
            .setActive(true);
        let above = NSBox::new(mtm);
        above.setBoxType(NSBoxType::Separator);
        view.addArrangedSubview(&above);
        let all = check_box(panel, &waiting.all, mtm);
        all.setAllowsMixedState(true);
        view.addArrangedSubview(&all);

        let rows = stack(COLUMN, 0.0, mtm);
        rows.setAlignment(NSLayoutAttribute::Leading);
        let scroll = form::from_the_top(&rows, mtm);
        view.addArrangedSubview(&scroll);
        let height = scroll.heightAnchor().constraintEqualToConstant(0.0);
        height.setActive(true);

        let foot = stack(ROW, 8.0, mtm);
        let buttons: Vec<_> = waiting
            .buttons
            .iter()
            .map(|button| {
                let button = push_button(panel, button, mtm);
                foot.addArrangedSubview(&button);
                button
            })
            .collect();
        view.addArrangedSubview(&foot);
        for wide in [&*above as &objc2_app_kit::NSView, &scroll] {
            wide.widthAnchor()
                .constraintEqualToAnchor(&view.widthAnchor())
                .setActive(true);
        }
        let mut links = Links {
            view,
            all,
            #[cfg(feature = "probe")]
            scroll,
            rows,
            height,
            lines: Vec::new(),
            buttons,
        };
        links.update(panel, waiting, mtm);
        links
    }

    /// Changes only what differs. New links are always the last ones.
    pub fn update(&mut self, panel: &KeyPanel, waiting: &Waiting, mtm: MainThreadMarker) {
        self.lines.retain(|line| {
            let stays = waiting.links.iter().any(|link| link.check.key == line.key);
            if !stays {
                line.row.removeFromSuperview();
            }
            stays
        });
        for link in &waiting.links {
            let line = self.lines.iter().find(|line| line.key == link.check.key);
            match line {
                Some(line) => line.update(link),
                None => {
                    let line = Line::new(panel, link, mtm);
                    self.rows.addArrangedSubview(&line.row);
                    line.row
                        .widthAnchor()
                        .constraintEqualToAnchor(&self.rows.widthAnchor())
                        .setActive(true);
                    line.update(link);
                    self.lines.push(line);
                }
            }
        }
        set(&self.all, &waiting.all);
        self.all.setTitle(&text(&waiting.all.label));
        for (button, new) in self.buttons.iter().zip(&waiting.buttons) {
            button.setTitle(&text(&new.label));
            button.setEnabled(new.enabled);
        }
        self.height.setConstant(self.tall(MOST));
    }

    fn tall(&self, most: f64) -> f64 {
        let line = self.lines.first();
        let line = line.map_or(0.0, |line| line.row.fittingSize().height);
        let count = self.lines.len() as f64;
        (line * if count > most { most } else { count }).ceil()
    }

    /// Makes the list shorter by this much, as far as it can be.
    pub fn shrink(&self, by: f64) {
        let least = self.tall(LEAST);
        let height = (self.height.constant() - by).max(least).floor();
        self.height.setConstant(height);
    }

    /// The control at a spot, scrolled into view.
    pub fn control(&self, spot: Spot) -> Option<&Retained<NSButton>> {
        match spot {
            Spot::Entry(_) | Spot::Filter | Spot::Link | Spot::Always => None,
            Spot::Check(0) => Some(&self.all),
            Spot::Check(at) => {
                let line = self.lines.get(at - 1)?;
                line.row.scrollRectToVisible(line.row.bounds());
                Some(&line.check)
            }
            Spot::Button(at) => self.buttons.get(at),
        }
    }
}

#[cfg(feature = "probe")]
impl Links {
    pub fn checks(&self) -> Vec<Retained<NSButton>> {
        let lines = self.lines.iter().map(|line| line.check.clone());
        std::iter::once(self.all.clone()).chain(lines).collect()
    }

    pub fn details(&self) -> Vec<String> {
        let lines = self.lines.iter();
        lines
            .map(|line| line.detail.stringValue().to_string())
            .collect()
    }

    pub fn buttons(&self) -> &[Retained<NSButton>] {
        &self.buttons
    }

    /// How far the list is scrolled, how much shows, and how long it is.
    pub fn scrolled(&self) -> [f64; 3] {
        self.view.layoutSubtreeIfNeeded();
        let shown = self.scroll.documentVisibleRect();
        [
            shown.origin.y,
            shown.size.height,
            self.rows.fittingSize().height,
        ]
    }
}

impl Line {
    fn new(panel: &KeyPanel, link: &WaitingLink, mtm: MainThreadMarker) -> Line {
        const SIDE: NSLayoutConstraintOrientation = NSLayoutConstraintOrientation::Horizontal;
        let check = check_box(panel, &link.check, mtm);
        check.setLineBreakMode(NSLineBreakMode::ByTruncatingMiddle);
        check.setToolTip(Some(&text(&link.check.label)));
        // The link gives way, and what says where it came from stays.
        check.setContentCompressionResistancePriority_forOrientation(100.0, SIDE);
        check.setContentHuggingPriority_forOrientation(100.0, SIDE);
        let detail = small("", mtm);
        detail.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
        detail.setContentHuggingPriority_forOrientation(700.0, SIDE);
        // The check box says it.
        detail.setAccessibilityElement(false);
        let row = stack(ROW, 8.0, mtm);
        row.setEdgeInsets(objc2_foundation::NSEdgeInsets {
            top: 3.0,
            left: 4.0,
            bottom: 3.0,
            right: 6.0,
        });
        row.addArrangedSubview(&check);
        row.addArrangedSubview(&detail);
        detail
            .widthAnchor()
            .constraintLessThanOrEqualToAnchor_multiplier(&row.widthAnchor(), 0.5)
            .setActive(true);
        Line {
            key: link.check.key.clone(),
            row,
            check,
            detail,
        }
    }

    fn update(&self, link: &WaitingLink) {
        set(&self.check, &link.check);
        self.detail.setStringValue(&text(&link.detail));
        let said = format!("{}, {}", link.check.label, link.detail);
        self.check.setAccessibilityLabel(Some(&text(&said)));
    }
}

/// Shows whether it is checked.
pub fn set(button: &NSButton, check: &Check) {
    button.setState(match check.on {
        Some(true) => NSControlStateValueOn,
        Some(false) => NSControlStateValueOff,
        None => NSControlStateValueMixed,
    });
}

fn check_box(panel: &KeyPanel, check: &Check, mtm: MainThreadMarker) -> Retained<NSButton> {
    // SAFETY: the panel lives as long as the program and has the method.
    let button = unsafe {
        NSButton::checkboxWithTitle_target_action(
            &text(&check.label),
            Some(panel),
            Some(sel!(checkLink:)),
            mtm,
        )
    };
    button.setImagePosition(NSCellImagePosition::ImageLeading);
    button.setIdentifier(Some(&text(check.key.as_str())));
    button
}

fn push_button(panel: &KeyPanel, button: &Button, mtm: MainThreadMarker) -> Retained<NSButton> {
    // SAFETY: the panel lives as long as the program and has the method.
    let native = unsafe {
        NSButton::buttonWithTitle_target_action(
            &text(&button.label),
            Some(panel),
            Some(sel!(pressButton:)),
            mtm,
        )
    };
    native.setIdentifier(Some(&text(button.key.as_str())));
    native.setFont(Some(&NSFont::systemFontOfSize(NSFont::systemFontSize())));
    native
}
