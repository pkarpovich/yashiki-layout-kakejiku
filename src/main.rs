use std::io::{self, BufRead, Write};

use anyhow::Result;

use yashiki_ipc::layout::{LayoutMessage, LayoutResult, WindowGeometry};

#[derive(Debug, Clone, Copy, PartialEq)]
enum MainPosition {
    Top,
    Bottom,
}

struct LayoutState {
    main_ratio: f64,
    main_position: MainPosition,
    inner_gap: u32,
    main_window_id: Option<u32>,
    focused_window_id: Option<u32>,
}

impl Default for LayoutState {
    fn default() -> Self {
        Self {
            main_ratio: 0.667,
            main_position: MainPosition::Bottom,
            inner_gap: 0,
            main_window_id: None,
            focused_window_id: None,
        }
    }
}

fn main() -> Result<()> {
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    let mut state = LayoutState::default();

    for line in stdin.lock().lines() {
        let line = line?;
        let msg: LayoutMessage = serde_json::from_str(&line)?;
        let result = handle_message(&mut state, msg);
        serde_json::to_writer(&mut stdout, &result)?;
        writeln!(stdout)?;
        stdout.flush()?;
    }

    Ok(())
}

fn handle_message(state: &mut LayoutState, msg: LayoutMessage) -> LayoutResult {
    match msg {
        LayoutMessage::Layout {
            width,
            height,
            windows,
        } => {
            let geometries = generate_layout(state, width, height, &windows);
            LayoutResult::Layout {
                windows: geometries,
            }
        }
        LayoutMessage::Command { cmd, args } => handle_command(state, &cmd, &args),
    }
}

fn handle_command(state: &mut LayoutState, cmd: &str, args: &[String]) -> LayoutResult {
    match cmd {
        "set-main-ratio" => {
            if let Some(ratio) = args.first().and_then(|s| s.parse::<f64>().ok()) {
                if (0.1..=0.9).contains(&ratio) {
                    state.main_ratio = ratio;
                    return LayoutResult::Ok;
                }
            }
            LayoutResult::Error {
                message: "invalid ratio (must be 0.1-0.9)".to_string(),
            }
        }
        "inc-main-ratio" => {
            let delta = args
                .first()
                .and_then(|s| s.parse::<f64>().ok())
                .unwrap_or(0.05);
            state.main_ratio = (state.main_ratio + delta).min(0.9);
            LayoutResult::Ok
        }
        "dec-main-ratio" => {
            let delta = args
                .first()
                .and_then(|s| s.parse::<f64>().ok())
                .unwrap_or(0.05);
            state.main_ratio = (state.main_ratio - delta).max(0.1);
            LayoutResult::Ok
        }
        "set-main-position" => {
            if let Some(pos) = args.first() {
                match pos.as_str() {
                    "top" | "t" => {
                        state.main_position = MainPosition::Top;
                        return LayoutResult::Ok;
                    }
                    "bottom" | "b" => {
                        state.main_position = MainPosition::Bottom;
                        return LayoutResult::Ok;
                    }
                    _ => {}
                }
            }
            LayoutResult::Error {
                message: "invalid position (use top/t or bottom/b)".to_string(),
            }
        }
        "toggle-main-position" => {
            state.main_position = match state.main_position {
                MainPosition::Top => MainPosition::Bottom,
                MainPosition::Bottom => MainPosition::Top,
            };
            LayoutResult::Ok
        }
        "set-inner-gap" => {
            if let Some(gap) = args.first().and_then(|s| s.parse::<u32>().ok()) {
                state.inner_gap = gap;
                return LayoutResult::Ok;
            }
            LayoutResult::Error {
                message: "invalid gap value".to_string(),
            }
        }
        "inc-inner-gap" => {
            let delta = args
                .first()
                .and_then(|s| s.parse::<u32>().ok())
                .unwrap_or(1);
            state.inner_gap = state.inner_gap.saturating_add(delta);
            LayoutResult::Ok
        }
        "dec-inner-gap" => {
            let delta = args
                .first()
                .and_then(|s| s.parse::<u32>().ok())
                .unwrap_or(1);
            state.inner_gap = state.inner_gap.saturating_sub(delta);
            LayoutResult::Ok
        }
        "focus-changed" => {
            if let Some(id) = args.first().and_then(|s| s.parse::<u32>().ok()) {
                state.focused_window_id = Some(id);
                LayoutResult::Ok
            } else {
                LayoutResult::Error {
                    message: "usage: focus-changed <window_id>".to_string(),
                }
            }
        }
        "zoom" => {
            let id = args
                .first()
                .and_then(|s| s.parse::<u32>().ok())
                .or(state.focused_window_id);
            if let Some(id) = id {
                state.main_window_id = Some(id);
                LayoutResult::Ok
            } else {
                LayoutResult::Error {
                    message: "no window to zoom (use: zoom <window_id> or focus a window first)"
                        .to_string(),
                }
            }
        }
        _ => LayoutResult::Error {
            message: format!("unknown command: {}", cmd),
        },
    }
}

fn generate_layout(
    state: &LayoutState,
    width: u32,
    height: u32,
    window_ids: &[u32],
) -> Vec<WindowGeometry> {
    if window_ids.is_empty() {
        return vec![];
    }

    let window_ids: Vec<u32> = if let Some(main_id) = state.main_window_id {
        if window_ids.contains(&main_id) {
            let mut reordered = vec![main_id];
            reordered.extend(window_ids.iter().filter(|&&id| id != main_id));
            reordered
        } else {
            window_ids.to_vec()
        }
    } else {
        window_ids.to_vec()
    };

    if window_ids.len() == 1 {
        return vec![WindowGeometry {
            id: window_ids[0],
            x: 0,
            y: 0,
            width,
            height,
        }];
    }

    let inner_gap = state.inner_gap;
    let stack_count = (window_ids.len() - 1) as u32;

    let available = height.saturating_sub(inner_gap);
    let main_height = (available as f64 * state.main_ratio) as u32;
    let stack_area_height = available.saturating_sub(main_height);

    let (main_y, stack_y) = match state.main_position {
        MainPosition::Top => (0, main_height + inner_gap),
        MainPosition::Bottom => (stack_area_height + inner_gap, 0),
    };

    let mut windows = Vec::with_capacity(window_ids.len());

    windows.push(WindowGeometry {
        id: window_ids[0],
        x: 0,
        y: main_y as i32,
        width,
        height: main_height,
    });

    let stack_total_gaps = inner_gap.saturating_mul(stack_count.saturating_sub(1));
    let stack_row_height = stack_area_height.saturating_sub(stack_total_gaps) / stack_count;

    for i in 0..stack_count as usize {
        let y_offset = i as u32 * (stack_row_height + inner_gap);
        let h = if i == stack_count as usize - 1 {
            stack_area_height.saturating_sub(y_offset)
        } else {
            stack_row_height
        };
        windows.push(WindowGeometry {
            id: window_ids[i + 1],
            x: 0,
            y: (stack_y + y_offset) as i32,
            width,
            height: h,
        });
    }

    windows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_single_window() {
        let state = LayoutState::default();
        let windows = generate_layout(&state, 1440, 2560, &[1]);
        assert_eq!(windows.len(), 1);
        assert_eq!(windows[0].x, 0);
        assert_eq!(windows[0].y, 0);
        assert_eq!(windows[0].width, 1440);
        assert_eq!(windows[0].height, 2560);
    }

    #[test]
    fn test_two_windows_main_bottom() {
        let state = LayoutState::default();
        let windows = generate_layout(&state, 1440, 2560, &[1, 2]);
        assert_eq!(windows.len(), 2);

        let main_height = (2560.0 * 0.667) as u32;
        let stack_height = 2560 - main_height;

        assert_eq!(windows[0].id, 1);
        assert_eq!(windows[0].y, stack_height as i32);
        assert_eq!(windows[0].height, main_height);
        assert_eq!(windows[0].width, 1440);

        assert_eq!(windows[1].id, 2);
        assert_eq!(windows[1].y, 0);
        assert_eq!(windows[1].height, stack_height);
        assert_eq!(windows[1].width, 1440);
    }

    #[test]
    fn test_two_windows_main_top() {
        let mut state = LayoutState::default();
        state.main_position = MainPosition::Top;
        let windows = generate_layout(&state, 1440, 2560, &[1, 2]);

        let main_height = (2560.0 * 0.667) as u32;

        assert_eq!(windows[0].id, 1);
        assert_eq!(windows[0].y, 0);
        assert_eq!(windows[0].height, main_height);

        assert_eq!(windows[1].id, 2);
        assert_eq!(windows[1].y, main_height as i32);
        assert_eq!(windows[1].height, 2560 - main_height);
    }

    #[test]
    fn test_three_windows_stack_splits_evenly() {
        let state = LayoutState::default();
        let windows = generate_layout(&state, 1440, 2560, &[1, 2, 3]);
        assert_eq!(windows.len(), 3);

        let main_height = (2560.0 * 0.667) as u32;
        let stack_area = 2560 - main_height;
        let row = stack_area / 2;

        assert_eq!(windows[0].id, 1);
        assert_eq!(windows[0].y, stack_area as i32);
        assert_eq!(windows[0].height, main_height);

        assert_eq!(windows[1].id, 2);
        assert_eq!(windows[1].y, 0);
        assert_eq!(windows[1].height, row);

        assert_eq!(windows[2].id, 3);
        assert_eq!(windows[2].y, row as i32);
        assert_eq!(windows[2].height, stack_area - row);
    }

    #[test]
    fn test_inner_gap() {
        let mut state = LayoutState::default();
        state.inner_gap = 8;
        let windows = generate_layout(&state, 1440, 2560, &[1, 2]);

        let available = 2560 - 8;
        let main_height = (available as f64 * 0.667) as u32;
        let stack_area = available - main_height;

        assert_eq!(windows[0].y, (stack_area + 8) as i32);
        assert_eq!(windows[0].height, main_height);
        assert_eq!(windows[1].y, 0);
        assert_eq!(windows[1].height, stack_area);
    }

    #[test]
    fn test_zoom_reorders_main() {
        let mut state = LayoutState::default();
        state.focused_window_id = Some(3);
        let result = handle_command(&mut state, "zoom", &[]);
        assert!(matches!(result, LayoutResult::Ok));
        assert_eq!(state.main_window_id, Some(3));

        let windows = generate_layout(&state, 1440, 2560, &[1, 2, 3]);
        assert_eq!(windows[0].id, 3);
    }

    #[test]
    fn test_zoomed_window_absent_falls_back() {
        let mut state = LayoutState::default();
        state.main_window_id = Some(99);
        let windows = generate_layout(&state, 1440, 2560, &[1, 2]);
        assert_eq!(windows[0].id, 1);
    }

    #[test]
    fn test_set_main_ratio_bounds() {
        let mut state = LayoutState::default();
        let result = handle_command(&mut state, "set-main-ratio", &["0.95".to_string()]);
        assert!(matches!(result, LayoutResult::Error { .. }));

        let result = handle_command(&mut state, "set-main-ratio", &["0.5".to_string()]);
        assert!(matches!(result, LayoutResult::Ok));
        assert_eq!(state.main_ratio, 0.5);
    }

    #[test]
    fn test_toggle_main_position() {
        let mut state = LayoutState::default();
        assert_eq!(state.main_position, MainPosition::Bottom);
        handle_command(&mut state, "toggle-main-position", &[]);
        assert_eq!(state.main_position, MainPosition::Top);
        handle_command(&mut state, "toggle-main-position", &[]);
        assert_eq!(state.main_position, MainPosition::Bottom);
    }

    #[test]
    fn test_focus_changed_no_retile() {
        let mut state = LayoutState::default();
        let result = handle_command(&mut state, "focus-changed", &["42".to_string()]);
        assert!(matches!(result, LayoutResult::Ok));
        assert_eq!(state.focused_window_id, Some(42));
    }
}
