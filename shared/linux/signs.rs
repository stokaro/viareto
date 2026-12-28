//! The symbolic icons installed for the desktop panel by either Linux shell.

/// The signs of Viareto for the panel, by their names, and the symbols that
/// it brings itself.
///
/// `-symbolic` is the only hyphen in a name. KDE looks into its theme first,
/// and for a name that is not there it cuts the name at the last hyphen: from
/// `viareto-filled-symbolic` it comes to the icon that the package installs.
const SIGNS: [(&str, &str); 5] = [
    (
        "com.stokaro.viareto.outline-symbolic",
        include_str!("icons/com.stokaro.viareto.outline-symbolic.svg"),
    ),
    (
        "com.stokaro.viareto.filled-symbolic",
        include_str!("icons/com.stokaro.viareto.filled-symbolic.svg"),
    ),
    (
        "com.stokaro.viareto.outline.marked-symbolic",
        include_str!("icons/com.stokaro.viareto.outline.marked-symbolic.svg"),
    ),
    (
        "com.stokaro.viareto.filled.marked-symbolic",
        include_str!("icons/com.stokaro.viareto.filled.marked-symbolic.svg"),
    ),
    // No icon theme has one.
    (
        "com.stokaro.viareto.code-symbolic",
        include_str!("icons/com.stokaro.viareto.code-symbolic.svg"),
    ),
];

pub(crate) fn write_signs(folder: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(folder)?;
    for (name, drawing) in SIGNS {
        std::fs::write(folder.join(format!("{name}.svg")), drawing)?;
    }
    Ok(())
}

/// The sign of Viareto that a name stands for.
pub(crate) fn sign(name: &str, is_marked: bool) -> &'static str {
    let (name, _) = match (name.ends_with("filled"), is_marked) {
        (false, false) => SIGNS[0],
        (true, false) => SIGNS[1],
        (false, true) => SIGNS[2],
        (true, true) => SIGNS[3],
    };
    name
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kde_does_not_cut_the_name_of_a_sign() {
        for (name, _) in SIGNS {
            assert_eq!(name.trim_end_matches("-symbolic").find('-'), None, "{name}");
        }
    }
}
