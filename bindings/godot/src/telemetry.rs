use crate::model::StreamSample;
use fly_ruler_proto_core::pb;
use godot::prelude::*;

pub fn signals(samples: Vec<StreamSample>) -> Array<VarDictionary> {
    let mut output = Array::new();
    for sample in samples {
        let schema = sample.schema;
        for (i, field) in schema.fields.into_iter().enumerate() {
            let mut row = VarDictionary::new();
            row.set("stream", schema.stream_id.as_str());
            row.set("name", schema.name.as_str());
            row.set("field", field.field_id.as_str());
            row.set("label", field.label.as_str());
            row.set("group", field.group.as_str());
            row.set("unit", field.unit.as_str());
            row.set("description", field.description.as_str());
            row.set("type", field.value_type);
            row.set("rate", schema.nominal_rate_hz.unwrap_or_default());
            if let Some(frame) = &sample.latest {
                row.set("timestamp", frame.timestamp_secs);
                row.set("age", sample.cursor - frame.timestamp_secs);
                if let Some(kind) = frame.frame.values.get(i).and_then(|v| v.kind.as_ref()) {
                    use pb::telemetry_value::Kind;
                    match kind {
                        Kind::F64Value(v) if v.is_finite() => row.set("value", *v),
                        Kind::I64Value(v) => row.set("value", *v),
                        Kind::BoolValue(v) => row.set("value", *v),
                        _ => {}
                    }
                }
            }
            output.push(&row);
        }
    }
    output
}

// Decode configuration text without file access or application-specific semantics.
#[derive(GodotClass)]
#[class(base=RefCounted,init)]
struct FlyRulerToml;
#[godot_api]
impl FlyRulerToml {
    #[func]
    fn parse_document(source: GString) -> Variant {
        match toml::from_str::<toml::Table>(&source.to_string()) {
            Ok(t) => to_variant(toml::Value::Table(t)),
            Err(e) => e.to_string().to_variant(),
        }
    }
}
fn to_variant(value: toml::Value) -> Variant {
    use toml::Value;
    match value {
        Value::Table(t) => {
            let mut d = VarDictionary::new();
            for (k, v) in t {
                d.set(k.as_str(), &to_variant(v));
            }
            d.to_variant()
        }
        Value::Array(a) => {
            let mut out = VarArray::new();
            for v in a {
                out.push(&to_variant(v));
            }
            out.to_variant()
        }
        Value::String(s) => s.to_variant(),
        Value::Float(v) => v.to_variant(),
        Value::Boolean(v) => v.to_variant(),
        Value::Integer(v) => v.to_variant(),
        Value::Datetime(d) => d.to_string().to_variant(),
    }
}
