//! Place et apparition du bandeau, demandées directement à Windows (en pixels réels de l'écran).
//! La bibliothèque d'affichage montre la fenêtre dès la première image, vide et n'importe où :
//! elle est donc « voilée » (présente mais invisible) jusqu'à ce qu'elle soit dessinée et à sa place.

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Cadre {
    pub x: i32,
    pub y: i32,
    pub l: i32,
    pub h: i32,
}

/// Coin en bas à droite de la zone de travail (au-dessus de la barre des tâches).
pub fn coin(zone: Cadre, l: i32, h: i32) -> [i32; 2] {
    [zone.x + zone.l - l - 14, zone.y + zone.h - h - 10]
}

#[cfg(windows)]
pub use win::*;

#[cfg(windows)]
mod win {
    use super::Cadre;
    use windows_sys::Win32::Foundation::{HWND, RECT};
    use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_CLOAK};
    use windows_sys::Win32::Graphics::Gdi::{CreateSolidBrush, GetMonitorInfoW, InvalidateRect, MonitorFromPoint, MonitorFromRect, MONITORINFO, MONITOR_DEFAULTTONULL, MONITOR_DEFAULTTOPRIMARY};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowRect, SetClassLongPtrW, SetWindowPos, GCLP_HBRBACKGROUND, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER};

    fn h(id: isize) -> HWND {
        id as HWND
    }

    /// Voile ou dévoile la fenêtre. Voilée, elle est dessinée normalement mais Windows ne la montre pas.
    pub fn voiler(id: isize, oui: bool) {
        let v: i32 = oui.into();
        // SAFETY: pointeur vers un entier local de la taille annoncée ; un identifiant périmé rend une erreur sans effet
        unsafe { DwmSetWindowAttribute(h(id), DWMWA_CLOAK as u32, (&raw const v).cast(), 4) };
    }

    /// Fond de la fenêtre avant tout dessin : bleu nuit au lieu de blanc.
    pub fn fond_sombre(id: isize) {
        // SAFETY: la brosse reste en vie jusqu'à la fin du programme, comme l'exige la classe de fenêtre
        unsafe {
            SetClassLongPtrW(h(id), GCLP_HBRBACKGROUND, CreateSolidBrush(0x0025_1910) as isize);
            InvalidateRect(h(id), std::ptr::null(), 1);
        }
    }

    pub fn cadre(id: isize) -> Option<Cadre> {
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        // SAFETY: r est un RECT valide
        (unsafe { GetWindowRect(h(id), &mut r) } != 0).then_some(Cadre { x: r.left, y: r.top, l: r.right - r.left, h: r.bottom - r.top })
    }

    pub fn placer(id: isize, p: [i32; 2]) {
        // SAFETY: appel simple, sans pointeur
        unsafe { SetWindowPos(h(id), std::ptr::null_mut(), p[0], p[1], 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS) };
    }

    /// Ce cadre est-il (même en partie) sur un écran allumé ?
    pub fn sur_un_ecran(c: Cadre) -> bool {
        let r = RECT { left: c.x, top: c.y, right: c.x.saturating_add(c.l), bottom: c.y.saturating_add(c.h) };
        // SAFETY: r est un RECT valide
        !unsafe { MonitorFromRect(&r, MONITOR_DEFAULTTONULL) }.is_null()
    }

    /// Zone de travail de l'écran principal (sans la barre des tâches).
    pub fn zone_principale() -> Option<Cadre> {
        // SAFETY: structure initialisée avec sa taille, comme demandé par Windows
        unsafe {
            let m = MonitorFromPoint(std::mem::zeroed(), MONITOR_DEFAULTTOPRIMARY);
            let mut i: MONITORINFO = std::mem::zeroed();
            i.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            (GetMonitorInfoW(m, &mut i) != 0).then(|| {
                let w = i.rcWork;
                Cadre { x: w.left, y: w.top, l: w.right - w.left, h: w.bottom - w.top }
            })
        }
    }

    pub fn bouton_enfonce() -> bool {
        // SAFETY: lecture de l'état des boutons de la souris
        unsafe { GetAsyncKeyState(VK_LBUTTON as i32) < 0 || GetAsyncKeyState(VK_RBUTTON as i32) < 0 }
    }
}

#[cfg(not(windows))]
mod autre {
    use super::Cadre;
    pub fn voiler(_: isize, _: bool) {}
    pub fn fond_sombre(_: isize) {}
    pub fn cadre(_: isize) -> Option<Cadre> {
        None
    }
    pub fn placer(_: isize, _: [i32; 2]) {}
    pub fn sur_un_ecran(_: Cadre) -> bool {
        true
    }
    pub fn zone_principale() -> Option<Cadre> {
        None
    }
    pub fn bouton_enfonce() -> bool {
        false
    }
}
#[cfg(not(windows))]
pub use autre::*;
