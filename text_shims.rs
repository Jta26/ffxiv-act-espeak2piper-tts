pub fn get_replacement_text(input: &str) -> String {
    match input {
        "AoE" => "A-O-E".to_string(),
        _ => input.to_string(),
    }
}