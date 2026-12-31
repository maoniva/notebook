//! PROTOTYPE: `make-web-demo-library <text file> <library file>`.

fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    let text = std::fs::read_to_string(&arguments[1]).expect("the text is read");
    notebook_test_support::make_web_demo_library(&text, std::path::Path::new(&arguments[2]));
}
