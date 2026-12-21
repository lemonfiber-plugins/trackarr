//! Trackarr's Torznab capabilities, read for the categories they name.

/// Each category Trackarr's Torznab capabilities name, a parent's subcategories with it,
/// each once and in order.
///
/// # Errors
///
/// Why they could not be read: Trackarr answered an error, or something that is not its
/// capabilities.
pub fn categories(xml: &str) -> Result<Vec<u32>, String> {
    let document = roxmltree::Document::parse(xml)
        .map_err(|_| "Trackarr answered its Torznab capabilities unreadably".to_owned())?;
    let root = document.root_element();
    match root.tag_name().name() {
        "caps" => {}
        "error" => {
            return Err(format!(
                "Trackarr refused its Torznab capabilities: {}",
                root.attribute("description").unwrap_or_default()
            ))
        }
        other => {
            return Err(format!(
                "Trackarr answered <{other}> for its Torznab capabilities"
            ))
        }
    }
    let mut named: Vec<u32> = root
        .children()
        .filter(|node| node.has_tag_name("categories"))
        .flat_map(|categories| categories.descendants())
        .filter(|node| node.has_tag_name("category") || node.has_tag_name("subcat"))
        .map(|node| {
            node.attribute("id")
                .and_then(|id| id.parse::<u32>().ok())
                .ok_or_else(|| "Trackarr named a category by no number".to_owned())
        })
        .collect::<Result<_, _>>()?;
    named.sort_unstable();
    named.dedup();
    Ok(named)
}

#[cfg(test)]
mod tests;
