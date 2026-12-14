// Unit names, order and ratios are adapted from Microsoft Calculator (MIT).
// See LICENSE-MICROSOFT-CALCULATOR.
use super::Unit;

pub const VOLUME: &[Unit] = &[
    Unit::new("Milliliters", 1.0, 0.0),
    Unit::new("Cubic centimeters", 1.0, 0.0),
    Unit::new("Liters", 1000.0, 0.0),
    Unit::new("Cubic meters", 1000000.0, 0.0),
    Unit::new("Teaspoons (US)", 4.92892159375, 0.0),
    Unit::new("Tablespoons (US)", 14.78676478125, 0.0),
    Unit::new("Fluid ounces (US)", 29.5735295625, 0.0),
    Unit::new("Cups (US)", 236.588237, 0.0),
    Unit::new("Pints (US)", 473.176473, 0.0),
    Unit::new("Quarts (US)", 946.352946, 0.0),
    Unit::new("Gallons (US)", 3785.411784, 0.0),
    Unit::new("Cubic inches", 16.387064, 0.0),
    Unit::new("Cubic feet", 28316.846592, 0.0),
    Unit::new("Cubic yards", 764554.857984, 0.0),
    Unit::new("Teaspoons (UK)", 5.919388020833333, 0.0),
    Unit::new("Tablespoons (UK)", 17.7581640625, 0.0),
    Unit::new("Fluid ounces (UK)", 28.4130625, 0.0),
    Unit::new("Pints (UK)", 568.26125, 0.0),
    Unit::new("Quarts (UK)", 1136.5225, 0.0),
    Unit::new("Gallons (UK)", 4546.09, 0.0),
];

pub const LENGTH: &[Unit] = &[
    Unit::new("Angstroms", 1e-10, 0.0),
    Unit::new("Nanometers", 1e-09, 0.0),
    Unit::new("Microns", 1e-06, 0.0),
    Unit::new("Millimeters", 0.001, 0.0),
    Unit::new("Centimeters", 0.01, 0.0),
    Unit::new("Meters", 1.0, 0.0),
    Unit::new("Kilometers", 1000.0, 0.0),
    Unit::new("Inches", 0.0254, 0.0),
    Unit::new("Feet", 0.3048, 0.0),
    Unit::new("Yards", 0.9144, 0.0),
    Unit::new("Miles", 1609.344, 0.0),
    Unit::new("Nautical miles", 1852.0, 0.0),
];

pub const WEIGHT: &[Unit] = &[
    Unit::new("Carats", 0.0002, 0.0),
    Unit::new("Milligrams", 1e-06, 0.0),
    Unit::new("Centigrams", 1e-05, 0.0),
    Unit::new("Decigrams", 0.0001, 0.0),
    Unit::new("Grams", 0.001, 0.0),
    Unit::new("Dekagrams", 0.01, 0.0),
    Unit::new("Hectograms", 0.1, 0.0),
    Unit::new("Kilograms", 1.0, 0.0),
    Unit::new("Metric tonnes", 1000.0, 0.0),
    Unit::new("Ounces", 0.028349523125, 0.0),
    Unit::new("Pounds", 0.45359237, 0.0),
    Unit::new("Stone", 6.35029318, 0.0),
    Unit::new("Short tons (US)", 907.18474, 0.0),
    Unit::new("Long tons (UK)", 1016.0469088, 0.0),
];

pub const TEMPERATURE: &[Unit] = &[
    Unit::new("Celsius", 1.0, 0.0),
    Unit::new("Fahrenheit", 0.5555555555555556, -17.77777777777778),
    Unit::new("Kelvin", 1.0, -273.15),
];

pub const ENERGY: &[Unit] = &[
    Unit::new("Electron volts", 1.602176565e-19, 0.0),
    Unit::new("Joules", 1.0, 0.0),
    Unit::new("Kilojoules", 1000.0, 0.0),
    Unit::new("Thermal calories", 4.184, 0.0),
    Unit::new("Food calories", 4184.0, 0.0),
    Unit::new("Foot-pounds", 1.3558179483314, 0.0),
    Unit::new("British thermal units", 1055.056, 0.0),
    Unit::new("Kilowatt-hours", 3600000.0, 0.0),
];

pub const AREA: &[Unit] = &[
    Unit::new("Square millimeters", 1e-06, 0.0),
    Unit::new("Square centimeters", 0.0001, 0.0),
    Unit::new("Square meters", 1.0, 0.0),
    Unit::new("Hectares", 10000.0, 0.0),
    Unit::new("Square kilometers", 1000000.0, 0.0),
    Unit::new("Square inches", 0.00064516, 0.0),
    Unit::new("Square feet", 0.09290304, 0.0),
    Unit::new("Square yards", 0.83612736, 0.0),
    Unit::new("Acres", 4046.8564224, 0.0),
    Unit::new("Square miles", 2589988.110336, 0.0),
    Unit::new("Pyeong", 3.3057851239669422, 0.0),
];

pub const SPEED: &[Unit] = &[
    Unit::new("Centimeters per second", 1.0, 0.0),
    Unit::new("Meters per second", 100.0, 0.0),
    Unit::new("Kilometers per hour", 27.77777777777778, 0.0),
    Unit::new("Feet per second", 30.48, 0.0),
    Unit::new("Miles per hour", 44.7, 0.0),
    Unit::new("Knots", 51.44, 0.0),
    Unit::new("Mach", 34030.0, 0.0),
];

pub const TIME: &[Unit] = &[
    Unit::new("Microseconds", 1e-06, 0.0),
    Unit::new("Milliseconds", 0.001, 0.0),
    Unit::new("Seconds", 1.0, 0.0),
    Unit::new("Minutes", 60.0, 0.0),
    Unit::new("Hours", 3600.0, 0.0),
    Unit::new("Days", 86400.0, 0.0),
    Unit::new("Weeks", 604800.0, 0.0),
    Unit::new("Years", 31557600.0, 0.0),
];

pub const POWER: &[Unit] = &[
    Unit::new("Watts", 1.0, 0.0),
    Unit::new("Kilowatts", 1000.0, 0.0),
    Unit::new("Horsepower (US)", 745.6998715822702, 0.0),
    Unit::new("Foot-pounds/minute", 0.0225969658055233, 0.0),
    Unit::new("BTUs/minute", 17.58426666666667, 0.0),
];

pub const DATA: &[Unit] = &[
    Unit::new("Bits", 1.25e-07, 0.0),
    Unit::new("Nibble", 5e-07, 0.0),
    Unit::new("Bytes", 1e-06, 0.0),
    Unit::new("Kilobits", 0.000125, 0.0),
    Unit::new("Kibibits", 0.000128, 0.0),
    Unit::new("Kilobytes", 0.001, 0.0),
    Unit::new("Kibibytes", 0.001024, 0.0),
    Unit::new("Megabits", 0.125, 0.0),
    Unit::new("Mebibits", 0.131072, 0.0),
    Unit::new("Megabytes", 1.0, 0.0),
    Unit::new("Mebibytes", 1.048576, 0.0),
    Unit::new("Gigabits", 125.0, 0.0),
    Unit::new("Gibibits", 134.217728, 0.0),
    Unit::new("Gigabytes", 1000.0, 0.0),
    Unit::new("Gibibytes", 1073.741824, 0.0),
    Unit::new("Terabits", 125000.0, 0.0),
    Unit::new("Tebibits", 137438.953472, 0.0),
    Unit::new("Terabytes", 1000000.0, 0.0),
    Unit::new("Tebibytes", 1099511.627776, 0.0),
    Unit::new("Petabits", 125000000.0, 0.0),
    Unit::new("Pebibits", 140737488.355328, 0.0),
    Unit::new("Petabytes", 1000000000.0, 0.0),
    Unit::new("Pebibytes", 1125899906.842624, 0.0),
    Unit::new("Exabits", 125000000000.0, 0.0),
    Unit::new("Exbibits", 144115188075.85587, 0.0),
    Unit::new("Exabytes", 1000000000000.0, 0.0),
    Unit::new("Exbibytes", 1152921504606.847, 0.0),
    Unit::new("Zetabits", 125000000000000.0, 0.0),
    Unit::new("Zebibits", 147573952589676.4, 0.0),
    Unit::new("Zetabytes", 1000000000000000.0, 0.0),
    Unit::new("Zebibytes", 1180591620717411.2, 0.0),
    Unit::new("Yottabits", 1.25e+17, 0.0),
    Unit::new("Yobibits", 1.5111572745182864e+17, 0.0),
    Unit::new("Yottabytes", 1e+18, 0.0),
    Unit::new("Yobibytes", 1.208925819614629e+18, 0.0),
];

pub const PRESSURE: &[Unit] = &[
    Unit::new("Atmospheres", 1.0, 0.0),
    Unit::new("Bars", 0.9869232667160128, 0.0),
    Unit::new("Kilopascals", 0.0098692326671601, 0.0),
    Unit::new("Millimeters of mercury ", 0.0013155687145324, 0.0),
    Unit::new("Pascals", 9.869232667160129e-06, 0.0),
    Unit::new("Pounds per square inch", 0.068045961016531, 0.0),
];

pub const ANGLE: &[Unit] = &[
    Unit::new("Degrees", 1.0, 0.0),
    Unit::new("Radians", 57.29577951308233, 0.0),
    Unit::new("Gradians", 0.9, 0.0),
];
