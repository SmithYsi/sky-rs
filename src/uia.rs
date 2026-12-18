//! UI Automation (Windows): lista controles de la ventana con foco con
//! numero, para apuntar/clicar sin gastar tokens en una captura completa.
//! Solo lectura en esta ronda: nunca clickea. Los campos password se
//! enmascaran (no se expone su nombre ni valor).

use std::collections::VecDeque;
use uiautomation::{UIAutomation, UIElement};

#[derive(Debug, Clone)]
pub struct UiItem {
    pub index: usize,
    pub name: String,
    pub control_type: String,
    pub click_point: Option<(i32, i32)>,
    pub enabled: bool,
    pub is_password: bool,
}
// is_password en UiItem: true si confirmado o si no se pudo confirmar.

/// Fail-closed: solo se muestra el nombre si is_password() confirma false.
/// Si la llamada falla (None) o es true, se enmascara.
fn display_name(real_name: String, is_password: Option<bool>) -> String {
    match is_password {
        Some(false) => real_name,
        _ => "[campo contraseña]".into(),
    }
}

fn describe(el: &UIElement, index: usize) -> UiItem {
    let is_password = el.is_password().ok();
    UiItem {
        index,
        // El nombre real nunca llega a la salida si hay duda (fail-closed).
        name: display_name(el.get_name().unwrap_or_default(), is_password),
        control_type: el.get_control_type().map(|c| format!("{c:?}")).unwrap_or_default(),
        click_point: el.get_click_point().ok().map(|p| (p.get_x(), p.get_y())),
        enabled: el.is_enabled().unwrap_or(false),
        is_password: is_password.unwrap_or(true),
    }
}

/// BFS acotado desde el elemento con foco (walker de vista de control).
pub fn list_focused(max: usize) -> Result<Vec<UiItem>, String> {
    if max == 0 { return Ok(Vec::new()); }
    let max = max.min(500); // clamp: ningun caller puede pedir BFS infinito
    let automation = UIAutomation::new().map_err(|e| format!("UIA no disponible: {e}"))?;
    let focused = automation.get_focused_element().map_err(|e| format!("sin elemento con foco: {e}"))?;
    let walker = automation.get_control_view_walker().map_err(|e| format!("sin walker: {e}"))?;

    let mut out = Vec::new();
    let mut queue: VecDeque<(UIElement, usize)> = VecDeque::new();
    // Desde el padre del elemento con foco: lista los controles de su ventana,
    // no solo el subarbol del control enfocado.
    let start = walker.get_parent(&focused).unwrap_or(focused);
    queue.push_back((start, 0));
    'outer: while let Some((el, depth)) = queue.pop_front() {
        out.push(describe(&el, out.len()));
        if out.len() >= max || depth >= 4 { continue; }
        if let Ok(mut child) = walker.get_first_child(&el) {
            loop {
                queue.push_back((child.clone(), depth + 1));
                if out.len() + queue.len() >= max { break 'outer; }
                match walker.get_next_sibling(&child) {
                    Ok(next) => child = next,
                    Err(_) => break,
                }
            }
        }
    }
    Ok(out)
}

/// Convierte un numero de la lista en un Click gateable. Puro/testeable.
/// Se niega: indice inexistente, sin punto de clic, campo password.
pub fn click_command_for(items: &[UiItem], n: usize) -> Result<crate::commands::Command, String> {
    let it = items.iter().find(|i| i.index == n)
        .ok_or_else(|| format!("no existe #{n} en la lista actual ({} items)", items.len()))?;
    if it.is_password {
        return Err(format!("negado: #{n} es campo contraseña, no se clickea"));
    }
    if !it.enabled {
        return Err(format!("negado: #{n} esta deshabilitado"));
    }
    let (x, y) = it.click_point.ok_or_else(|| format!("#{n} no tiene punto de clic"))?;
    Ok(crate::commands::Command::Click { x, y, double: false })
}

#[cfg(test)]
mod tests {
    use super::{display_name, UiItem};
    #[test]
    fn mascara_fail_closed() {
        assert_eq!(display_name("Guardar".into(), Some(false)), "Guardar");
        assert_eq!(display_name("secreto".into(), Some(true)), "[campo contraseña]");
        // is_password() fallo -> None -> enmascarar igual (fix reviewer)
        assert_eq!(display_name("secreto".into(), None), "[campo contraseña]");
    }
    #[test]
    fn click_por_numero() {
        use super::click_command_for;
        use crate::commands::Command;
        let items = vec![
            UiItem { index: 0, name: "OK".into(), control_type: "Button".into(), click_point: Some((10, 20)), enabled: true, is_password: false },
            UiItem { index: 1, name: "[campo contraseña]".into(), control_type: "Edit".into(), click_point: Some((30, 40)), enabled: true, is_password: true },
            UiItem { index: 2, name: "Sin punto".into(), control_type: "Pane".into(), click_point: None, enabled: true, is_password: false },
            UiItem { index: 3, name: "Off".into(), control_type: "Button".into(), click_point: Some((50, 60)), enabled: false, is_password: false },
        ];
        assert_eq!(click_command_for(&items, 0).unwrap(), Command::Click { x: 10, y: 20, double: false });
        assert!(click_command_for(&items, 1).unwrap_err().contains("contraseña"));
        assert!(click_command_for(&items, 2).is_err());
        assert!(click_command_for(&items, 99).is_err());
        assert!(click_command_for(&items, 3).unwrap_err().contains("deshabilitado"));
    }
}
