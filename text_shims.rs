
// replacements
static REPLACEMENTS: &[(&str, &str)] = &[
    ("AoE", "A-O-E"),
];

pub fn get_replacement_text(input: &str) -> String {
    let mut output = input.to_string();
    for (key, value) in REPLACEMENTS {
        output = output.replace(key, value);
    }
    output
}