//! Bảng đơn vị. `factor` quy về đơn vị gốc của nhóm.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cat { Length, Mass, Temp, Area, Volume, Speed, Time, Data, Rate, Energy, Power, Pressure, Angle, Css }

pub struct Unit {
    pub cat: Cat,
    /// Ký hiệu hiển thị; `names[0]` cũng khớp phân biệt hoa thường trước.
    pub names: &'static [&'static str],
    pub factor: f64,
    /// Đơn vị đích khi người dùng không ghi rõ.
    pub to: &'static str,
}

macro_rules! u {
    ($c:ident, $f:expr, $to:expr, $($n:expr),+) => {
        Unit { cat: Cat::$c, names: &[$($n),+], factor: $f, to: $to }
    };
}

pub static UNITS: &[Unit] = &[
    u!(Length, 1.0, "ft", "m", "mét", "met", "meter", "meters", "metre"),
    u!(Length, 1e3, "mi", "km", "kilomet", "kilometer", "kilometers", "cây số"),
    u!(Length, 1e-1, "in", "dm"),
    u!(Length, 1e-2, "in", "cm", "centimet"),
    u!(Length, 1e-3, "in", "mm", "milimet"),
    u!(Length, 1e-6, "mm", "µm", "um", "micron"),
    u!(Length, 1e-9, "µm", "nm", "nanomet"),
    u!(Length, 0.0254, "cm", "in", "inch", "inches", "\""),
    u!(Length, 0.3048, "m", "ft", "foot", "feet", "'"),
    u!(Length, 0.9144, "m", "yd", "yard", "yards"),
    u!(Length, 1609.344, "km", "mi", "mile", "miles", "dặm"),
    u!(Length, 1852.0, "km", "nmi", "hải lý"),
    u!(Mass, 1.0, "lb", "kg", "kilogram", "ký", "cân", "kí"),
    u!(Mass, 1e-3, "oz", "g", "gram", "gam"),
    u!(Mass, 1e-6, "g", "mg"),
    u!(Mass, 1e3, "lb", "t", "tấn", "tan", "tonne", "ton"),
    u!(Mass, 100.0, "kg", "tạ"),
    u!(Mass, 10.0, "kg", "yến"),
    u!(Mass, 0.0375, "g", "lượng", "cây vàng", "luong"),
    u!(Mass, 0.00375, "g", "chỉ", "chi"),
    u!(Mass, 0.45359237, "kg", "lb", "lbs", "pound", "pounds"),
    u!(Mass, 0.028349523125, "g", "oz", "ounce", "ounces"),
    u!(Temp, 1.0, "°F", "°C", "c", "celsius", "độ c", "do c"),
    u!(Temp, 1.0, "°C", "°F", "f", "fahrenheit", "độ f", "do f"),
    u!(Temp, 1.0, "°C", "K", "kelvin"),
    u!(Area, 1.0, "ft²", "m²", "m2", "mét vuông", "met vuong"),
    u!(Area, 1e-4, "in²", "cm²", "cm2"),
    u!(Area, 1e6, "ha", "km²", "km2"),
    u!(Area, 1e4, "m²", "ha", "hecta", "hectare"),
    u!(Area, 360.0, "m²", "sào (north)", "sào", "sao"),
    u!(Area, 3600.0, "m²", "mẫu (north)", "mẫu"),
    u!(Area, 0.09290304, "m²", "ft²", "ft2", "sqft"),
    u!(Area, 0.00064516, "cm²", "in²", "in2"),
    u!(Area, 4046.8564224, "ha", "acre", "acres"),
    u!(Volume, 1.0, "gal", "L", "lít", "lit", "liter", "liters", "litre"),
    u!(Volume, 1e-3, "fl oz", "ml", "cc"),
    u!(Volume, 1e3, "L", "m³", "m3", "khối"),
    u!(Volume, 3.785411784, "L", "gal", "gallon", "gallons"),
    u!(Volume, 0.0295735295625, "ml", "fl oz", "floz"),
    u!(Volume, 0.2365882365, "ml", "cup", "cups"),
    u!(Volume, 0.01478676478125, "ml", "tbsp"),
    u!(Volume, 0.00492892159375, "ml", "tsp"),
    u!(Speed, 1.0, "km/h", "m/s", "mps"),
    u!(Speed, 1.0 / 3.6, "mph", "km/h", "kmh", "kph"),
    u!(Speed, 0.44704, "km/h", "mph"),
    u!(Speed, 1852.0 / 3600.0, "km/h", "knot", "kn", "knots"),
    u!(Time, 1.0, "min", "s", "sec", "giây", "second", "seconds"),
    u!(Time, 1e-3, "s", "ms", "mili giây"),
    u!(Time, 60.0, "h", "min", "phút", "mins", "minute", "minutes", "m"),
    u!(Time, 3600.0, "min", "h", "giờ", "hr", "hour", "hours", "tiếng"),
    u!(Time, 86400.0, "h", "day", "d", "ngày", "days"),
    u!(Time, 604800.0, "day", "week", "tuần", "weeks", "w"),
    u!(Time, 31557600.0, "day", "year", "năm", "years", "nam"),
    u!(Data, 1.0, "KiB", "B", "byte", "bytes"),
    u!(Data, 1e3, "KiB", "KB", "kB"),
    u!(Data, 1e6, "MiB", "MB"),
    u!(Data, 1e9, "GiB", "GB"),
    u!(Data, 1e12, "TiB", "TB"),
    u!(Data, 1024.0, "KB", "KiB"),
    u!(Data, 1048576.0, "MB", "MiB"),
    u!(Data, 1073741824.0, "GB", "GiB"),
    u!(Data, 1099511627776.0, "TB", "TiB"),
    u!(Data, 0.125, "B", "bit", "bits"),
    u!(Data, 125.0, "KB", "Kb", "kbit"),
    u!(Data, 125e3, "MB", "Mb", "mbit"),
    u!(Data, 125e6, "GB", "Gb", "gbit"),
    u!(Rate, 1e6, "MB/s", "Mbps"),
    u!(Rate, 1e9, "MB/s", "Gbps"),
    u!(Rate, 1e3, "KB/s", "Kbps"),
    u!(Rate, 8e6, "Mbps", "MB/s"),
    u!(Rate, 8e3, "Kbps", "KB/s"),
    u!(Rate, 8e9, "Gbps", "GB/s"),
    u!(Energy, 1.0, "cal", "J", "joule"),
    u!(Energy, 1e3, "kcal", "kJ"),
    u!(Energy, 4.184, "J", "cal"),
    u!(Energy, 4184.0, "kJ", "kcal", "calo"),
    u!(Energy, 3600.0, "kJ", "Wh"),
    u!(Energy, 3.6e6, "kJ", "kWh", "số điện"),
    u!(Energy, 1055.05585262, "kJ", "BTU"),
    u!(Power, 1.0, "hp", "W", "watt"),
    u!(Power, 1e3, "hp", "kW"),
    u!(Power, 745.6998715822702, "kW", "hp", "mã lực"),
    u!(Power, 0.29307107017, "W", "BTU/h", "btuh"),
    u!(Pressure, 1.0, "bar", "Pa"),
    u!(Pressure, 1e3, "bar", "kPa"),
    u!(Pressure, 1e5, "psi", "bar"),
    u!(Pressure, 6894.757293168, "bar", "psi"),
    u!(Pressure, 101325.0, "bar", "atm"),
    u!(Pressure, 133.322387415, "kPa", "mmHg"),
    u!(Angle, 1.0, "rad", "°", "deg", "độ", "degree", "degrees"),
    u!(Angle, 57.29577951308232, "°", "rad", "radian", "radians"),
    u!(Css, 1.0, "rem", "px"),
    u!(Css, 16.0, "px", "rem", "em"),
    u!(Css, 4.0 / 3.0, "px", "pt"),
];

/// Các đơn vị khớp tên. Khớp đúng hoa thường đứng trước ("Mb" ≠ "MB").
pub fn lookup(name: &str) -> Vec<&'static Unit> {
    let name = name.trim();
    let exact: Vec<_> = UNITS.iter().filter(|u| u.names.contains(&name)).collect();
    let low = name.to_lowercase();
    let mut out = exact;
    for u in UNITS {
        if u.names.iter().any(|n| n.to_lowercase() == low) && !out.iter().any(|o| std::ptr::eq(*o, u)) {
            out.push(u);
        }
    }
    // "gb", "mb" viết thường: hiểu là byte chứ không phải bit
    if low == name && out.len() > 1 && out.iter().all(|u| u.cat == Cat::Data) {
        out.sort_by(|a, b| b.factor.total_cmp(&a.factor));
    }
    out
}

pub fn convert(v: f64, from: &Unit, to: &Unit) -> f64 {
    if from.cat == Cat::Temp {
        let k = match from.names[0] {
            "°C" => v + 273.15,
            "°F" => (v + 459.67) * 5.0 / 9.0,
            _ => v,
        };
        return match to.names[0] {
            "°C" => k - 273.15,
            "°F" => k * 9.0 / 5.0 - 459.67,
            _ => k,
        };
    }
    v * from.factor / to.factor
}
