use openrage_app::metadata::{Encoding, Xml};

pub(super) const MAP: &str = "<CMapData>\n  <name>test map</name>\n  <entities>\n    <Item>\n      <archetypeName>alpha</archetypeName>\n      <flags value=\"16\"/>\n    </Item>\n    <Item>\n      <archetypeName>beta</archetypeName>\n    </Item>\n  </entities>\n</CMapData>\n";

pub(super) fn xml(text: &str, encoding: Encoding) -> Xml {
    Xml { text: text.into(), encoding, root: None, errors: Vec::new() }
}
