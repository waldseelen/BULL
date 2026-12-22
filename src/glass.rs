//! Blur behind the two launcher surfaces.
//!
//! The launcher is a per-pixel layered window, which cannot blur by itself. A
//! second, non-activating window sits directly beneath it and carries one
//! composition visual per surface: the host backdrop brush clipped to the same
//! rounded rectangle. Nothing else is drawn there, so the gap and the corners
//! stay transparent. A DWM system backdrop is not used: it covers the whole
//! window rectangle, ignores window regions and turns solid grey on a window
//! that is never active.
use super::*;
use bull::Surface;
use windows::{
    System::DispatcherQueueController,
    UI::Composition::{
        CompositionRoundedRectangleGeometry, Compositor, Desktop::DesktopWindowTarget, SpriteVisual,
    },
    Win32::{
        Foundation::HWND as TargetWindow,
        System::WinRT::{
            Composition::ICompositorDesktopInterop, CreateDispatcherQueueController,
            DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT, DispatcherQueueOptions,
        },
    },
    core::{Interface, Result},
};
use windows_numerics::Vector2;
use windows_sys::Win32::Graphics::Dwm::{
    DWMWA_TRANSITIONS_FORCEDISABLED, DWMWA_USE_HOSTBACKDROPBRUSH, DwmSetWindowAttribute,
};

#[derive(Clone, Copy, PartialEq)]
struct Layout {
    pos: (i32, i32),
    surfaces: [Surface; 2],
    scale: f32,
}

struct Pane {
    visual: SpriteVisual,
    geometry: CompositionRoundedRectangleGeometry,
}

// Field order is release order: visuals and target before compositor and queue.
struct Blur {
    panes: [Pane; 2],
    _target: DesktopWindowTarget,
    _compositor: Compositor,
    _queue: DispatcherQueueController,
    window: Window,
}

struct Window(HWND);

impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.0);
        }
    }
}

#[derive(Default)]
enum State {
    /// Nothing is created until a translucent launcher is first shown.
    #[default]
    Idle,
    Ready(Box<Blur>),
    /// Windows 10, or composition failed: the launcher keeps plain alpha.
    Unavailable,
}

#[derive(Default)]
pub struct Backdrop {
    state: State,
    shown: Option<Layout>,
}

fn flag(window: HWND, attribute: i32) -> Result<()> {
    let on = 1i32;
    let code =
        unsafe { DwmSetWindowAttribute(window, attribute as u32, (&on as *const i32).cast(), 4) };
    windows::core::HRESULT(code).ok()
}

impl Blur {
    fn new() -> Result<Self> {
        // Lets the composition test exercise the fallback on a system with blur.
        if isolated() && std::env::var_os("BULL_TEST_NO_BLUR").is_some() {
            return Err(windows::core::Error::from_hresult(windows::core::HRESULT(
                0x80004001_u32 as i32,
            )));
        }
        unsafe {
            let window = Window(CreateWindowExW(
                WS_EX_TOPMOST
                    | WS_EX_NOACTIVATE
                    | WS_EX_TOOLWINDOW
                    | WS_EX_NOREDIRECTIONBITMAP
                    | WS_EX_TRANSPARENT,
                wide("STATIC").as_ptr(),
                null(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            ));
            if window.0.is_null() {
                return Err(windows::core::Error::from_thread());
            }
            // Fails before Windows 11, which is the supported fallback.
            flag(window.0, DWMWA_USE_HOSTBACKDROPBRUSH)?;
            let _ = flag(window.0, DWMWA_TRANSITIONS_FORCEDISABLED);
            let queue = CreateDispatcherQueueController(DispatcherQueueOptions {
                dwSize: size_of::<DispatcherQueueOptions>() as u32,
                threadType: DQTYPE_THREAD_CURRENT,
                apartmentType: DQTAT_COM_NONE,
            })?;
            let compositor = Compositor::new()?;
            let target = compositor
                .cast::<ICompositorDesktopInterop>()?
                .CreateDesktopWindowTarget(TargetWindow(window.0), false)?;
            let root = compositor.CreateContainerVisual()?;
            target.SetRoot(&root)?;
            let brush = compositor.CreateHostBackdropBrush()?;
            let pane = || -> Result<Pane> {
                let visual = compositor.CreateSpriteVisual()?;
                visual.SetBrush(&brush)?;
                let geometry = compositor.CreateRoundedRectangleGeometry()?;
                visual.SetClip(&compositor.CreateGeometricClipWithGeometry(&geometry)?)?;
                root.Children()?.InsertAtTop(&visual)?;
                Ok(Pane { visual, geometry })
            };
            Ok(Self {
                panes: [pane()?, pane()?],
                _target: target,
                _compositor: compositor,
                _queue: queue,
                window,
            })
        }
    }

    fn place(&self, launcher: HWND, l: &Layout) -> Result<()> {
        let s = l.scale;
        let [_, dock] = l.surfaces;
        for (pane, ([x, y, w, h], r)) in self.panes.iter().zip(l.surfaces) {
            let size = Vector2 { X: w * s, Y: h * s };
            pane.visual.SetOffset(windows_numerics::Vector3 {
                X: x * s,
                Y: y * s,
                Z: 0.,
            })?;
            pane.visual.SetSize(size)?;
            pane.geometry.SetSize(size)?;
            pane.geometry
                .SetCornerRadius(Vector2 { X: r * s, Y: r * s })?;
        }
        // The region only limits hit testing, so clicks in the gap and corners
        // reach whatever is underneath. It sits a pixel outside the drawn edge.
        unsafe {
            let [panel, dock_region] = l.surfaces.map(|([x, y, w, h], r)| {
                CreateRoundRectRgn(
                    (x * s).floor() as i32,
                    (y * s).floor() as i32,
                    ((x + w) * s).ceil() as i32 + 1,
                    ((y + h) * s).ceil() as i32 + 1,
                    (r * s * 2.) as i32,
                    (r * s * 2.) as i32,
                )
            });
            CombineRgn(panel, panel, dock_region, RGN_OR);
            DeleteObject(dock_region);
            if SetWindowRgn(self.window.0, panel, 0) == 0 {
                DeleteObject(panel);
                return Err(windows::core::Error::from_thread());
            }
            let ([_, dock_y, _, dock_h], _) = dock;
            if SetWindowPos(
                self.window.0,
                launcher,
                l.pos.0,
                l.pos.1,
                (WIDTH * s).ceil() as i32,
                ((dock_y + dock_h) * s).ceil() as i32 + 1,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            ) == 0
            {
                return Err(windows::core::Error::from_thread());
            }
        }
        Ok(())
    }
}

impl Backdrop {
    pub fn hide(&mut self) {
        if self.shown.take().is_some()
            && let State::Ready(blur) = &self.state
        {
            unsafe {
                ShowWindow(blur.window.0, SW_HIDE);
            }
        }
    }
    pub fn show(&mut self, launcher: HWND, pos: POINT, surfaces: [Surface; 2], scale: f32) {
        let layout = Layout {
            pos: (pos.x, pos.y),
            surfaces,
            scale,
        };
        if self.shown == Some(layout) {
            return;
        }
        if matches!(self.state, State::Idle) {
            self.state = match Blur::new() {
                Ok(blur) => State::Ready(Box::new(blur)),
                Err(e) => Self::unavailable(&e),
            };
        }
        let State::Ready(blur) = &self.state else {
            return;
        };
        match blur.place(launcher, &layout) {
            Ok(()) => self.shown = Some(layout),
            Err(e) => {
                self.shown = None;
                self.state = Self::unavailable(&e);
            }
        }
    }
    fn unavailable(e: &windows::core::Error) -> State {
        store::log(&format!("Background blur unavailable: {}", e.code().0));
        State::Unavailable
    }
}
