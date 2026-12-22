use super::appearance::{
    AppearanceState, DrawCtx, Layout, SliderKind, SliderSpec, draw_focus_ring, draw_slider_row,
};
use super::theme::*;
use super::*;

pub unsafe fn paint(
    hdc: HDC,
    l: &Layout,
    st: &AppearanceState,
    p: &Palette,
    font: HFONT,
    small: HFONT,
    bold: HFONT,
) {
    let ctx = DrawCtx { p, font, small };
    unsafe {
        let u = |v: i32| l.u(v);
        // 1. Live Desktop Preview Card
        round_fill(hdc, l.r(0, 0, 646, 174), u(14), p.card, Some(p.border));
        let screen = l.r(16, 14, 614, 134);
        let wall = if p.light {
            rgb(0xdce5f0)
        } else {
            rgb(0x101319)
        };
        round_fill(hdc, screen, u(10), wall, Some(p.border));
        round_fill(
            hdc,
            RECT {
                left: screen.left + 1,
                right: screen.right - 1,
                top: screen.bottom - u(9),
                bottom: screen.bottom - 1,
            },
            u(3),
            if p.light {
                rgb(0xcbd5e1)
            } else {
                rgb(0x1e222b)
            },
            None,
        );
        // Simulated BULL launcher scaled & positioned live
        let sc = st.scale_pct as f32 / 100.0;
        let lw = ((150.0 * sc) as i32).clamp(64, 240);
        let lh = ((36.0 * sc) as i32).clamp(18, 60);
        let sw = (screen.right - screen.left - u(lw)).max(0);
        let sh = (screen.bottom - screen.top - u(lh + 12)).max(0);
        let lx = screen.left + (sw * st.pos_x / 100);
        let ly = screen.top + u(4) + (sh * st.pos_y / 100);
        let l_light = st.theme == "light" || (st.theme == "system" && p.light);
        let l_accent = rgb(accent_hex(&st.accent, l_light));
        let l_bg = blend(
            wall,
            if l_light {
                rgb(0xf8f8fa)
            } else {
                rgb(0x1b1e25)
            },
            if st.transparency { st.opacity } else { 100 },
        );
        round_fill(
            hdc,
            RECT {
                left: lx,
                top: ly,
                right: lx + u(lw),
                bottom: ly + u(lh),
            },
            u((10.0 * sc) as i32).max(6),
            l_bg,
            Some(l_accent),
        );
        let dot_d = u((8.0 * sc) as i32).max(4);
        let dot_y = ly + (u(lh) - dot_d) / 2;
        round_fill(
            hdc,
            RECT {
                left: lx + u(8),
                top: dot_y,
                right: lx + u(8) + dot_d,
                bottom: dot_y + dot_d,
            },
            dot_d,
            l_accent,
            None,
        );
        let cap = format!(
            "Preview  ·  {}%  ·  ({}, {})  ·  {}% opacity",
            st.scale_pct, st.pos_x, st.pos_y, st.opacity
        );
        text_rect(
            hdc,
            &cap,
            l.r(18, 150, 610, 20),
            p.muted,
            small,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );

        // 2. Size & Opacity Card
        round_fill(hdc, l.r(0, 188, 646, 90), u(12), p.card, Some(p.border));
        draw_slider_row(
            hdc,
            l,
            SliderSpec::new(
                SliderKind::Scale,
                "Interface scale",
                st.scale_pct,
                50,
                150,
                "%",
            ),
            &ctx,
        );
        draw_slider_row(
            hdc,
            l,
            SliderSpec::new(SliderKind::Opacity, "Opacity", st.opacity, 50, 100, "%"),
            &ctx,
        );
        text_rect(
            hdc,
            "Translucent glass",
            l.r(470, 204, 102, 26),
            p.fg,
            small,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        let tr = l.transparency_rect();
        draw_switch(
            hdc,
            tr.left,
            tr.top,
            tr.right - tr.left,
            tr.bottom - tr.top,
            st.transparency,
            p,
        );

        // 3. Position Card
        round_fill(hdc, l.r(0, 290, 646, 114), u(12), p.card, Some(p.border));
        text_rect(
            hdc,
            "Position & Anchor",
            l.r(18, 296, 200, 20),
            p.muted,
            bold,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        draw_slider_row(
            hdc,
            l,
            SliderSpec::new(SliderKind::PosX, "Horizontal (X)", st.pos_x, 0, 100, "%"),
            &ctx,
        );
        draw_slider_row(
            hdc,
            l,
            SliderSpec::new(SliderKind::PosY, "Vertical (Y)", st.pos_y, 0, 100, "%"),
            &ctx,
        );
        let active = st.active_preset();
        for i in 0..9 {
            let pr = l.preset_rect(i);
            let sel = active == Some(i);
            round_fill(
                hdc,
                pr,
                u(6),
                if sel { p.accent } else { p.card_alt },
                Some(if sel { p.accent } else { p.border }),
            );
            let cx = (pr.left + pr.right) / 2;
            let cy = (pr.top + pr.bottom) / 2;
            let d = u(5);
            round_fill(
                hdc,
                RECT {
                    left: cx - d,
                    top: cy - d,
                    right: cx + d,
                    bottom: cy + d,
                },
                d * 2,
                if sel { p.accent_fg } else { p.muted },
                None,
            );
        }

        // 4. Theme, Accent & Motion Card
        round_fill(hdc, l.r(0, 416, 646, 92), u(12), p.card, Some(p.border));
        text_rect(
            hdc,
            "Theme",
            l.r(18, 428, 86, 28),
            p.fg,
            font,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        for (i, (id, lbl)) in [("system", "System"), ("light", "Light"), ("dark", "Dark")]
            .iter()
            .enumerate()
        {
            let tr = l.theme_rect(i);
            let sel = st.theme == *id;
            round_fill(
                hdc,
                tr,
                u(8),
                if sel { p.accent } else { p.card_alt },
                Some(if sel { p.accent } else { p.border }),
            );
            text_rect(
                hdc,
                lbl,
                tr,
                if sel { p.accent_fg } else { p.fg },
                small,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
        }
        for (i, (id, _)) in ACCENTS.iter().enumerate() {
            let ar = l.accent_rect(i);
            let c = rgb(accent_hex(id, p.light));
            if st.accent == *id {
                round_fill(
                    hdc,
                    RECT {
                        left: ar.left - u(3),
                        top: ar.top - u(3),
                        right: ar.right + u(3),
                        bottom: ar.bottom + u(3),
                    },
                    u(20),
                    p.card,
                    Some(p.fg),
                );
            }
            round_fill(hdc, ar, u(20), c, None);
        }
        text_rect(
            hdc,
            "Reduced motion",
            l.r(18, 468, 110, 26),
            p.fg,
            small,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        for (i, (id, lbl)) in [("system", "System"), ("on", "On"), ("off", "Off")]
            .iter()
            .enumerate()
        {
            let mr = l.motion_rect(i);
            let sel = st.reduced_motion == *id;
            round_fill(
                hdc,
                mr,
                u(7),
                if sel { p.accent } else { p.card_alt },
                Some(if sel { p.accent } else { p.border }),
            );
            text_rect(
                hdc,
                lbl,
                mr,
                if sel { p.accent_fg } else { p.fg },
                small,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
        }
        let rr = l.reset_rect();
        round_fill(hdc, rr, u(8), p.btn_bg, Some(p.btn_border));
        text_rect(
            hdc,
            "Reset defaults",
            rr,
            p.fg,
            small,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        if let Some(target) = st.focus {
            let fr = l.focus_rect(target);
            let rad = match target {
                super::appearance::AppFocus::Accent(_) => u(24),
                super::appearance::AppFocus::Transparency => u(26),
                _ => u(10),
            };
            draw_focus_ring(hdc, fr, rad, p.accent);
        }
    }
}
