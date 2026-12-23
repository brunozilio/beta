use json::Value;
use sdk::{Image, Output};

fn text(value: &str) -> Value {
    Value::String(value.to_string())
}

fn object(fields: Vec<(&str, Value)>) -> Value {
    let owned = fields.into_iter().map(|(name, v)| (name.to_string(), v));
    Value::Object(owned.collect())
}

pub fn encode(outcome: &Result<Output, String>) -> String {
    let body = match outcome {
        Ok(output) => {
            let images = output.images.iter().map(|image| {
                object(vec![
                    ("media_type", text(&image.media_type)),
                    ("data", text(&image.data)),
                ])
            });
            object(vec![
                ("text", text(&output.text)),
                ("images", Value::Array(images.collect())),
            ])
        }
        Err(problem) => object(vec![("error", text(problem))]),
    };
    body.to_json()
}

pub fn decode(body: &str) -> Result<Output, String> {
    let body = json::parse(body)
        .map_err(|_| "the computer sent an answer that cannot be read".to_string())?;
    let field = |of: &Value, name: &str| {
        let found = of.get(name).and_then(Value::as_str);
        found.unwrap_or_default().to_string()
    };
    if let Some(problem) = body.get("error") {
        let told = problem.as_str().map(str::to_string);
        return Err(told.unwrap_or_else(|| field(problem, "message")));
    }
    let images = body.get("images").and_then(Value::as_array);
    let images = images.unwrap_or_default().iter().map(|image| Image {
        media_type: field(image, "media_type"),
        data: field(image, "data"),
    });
    Ok(Output {
        text: field(&body, "text"),
        images: images.collect(),
    })
}

#[cfg(test)]
mod tests;
