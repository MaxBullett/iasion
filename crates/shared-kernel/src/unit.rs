//! What is counted (glossary: Unit): in R1 the national currencies of ISO 4217.

/// The list and what it says of each. A variant is the code in Rust's spelling.
macro_rules! currencies {
    ($($name:ident $code:literal $decimals:literal,)*) => {
        /// What is counted: a national currency. A household has one (S-017).
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Unit {
            $($name,)*
        }

        impl Unit {
            /// Every unit, in the order of their codes.
            pub const ALL: &[Self] = &[$(Self::$name,)*];

            /// The ISO 4217 code.
            pub fn code(&self) -> &'static str {
                match self {
                    $(Self::$name => $code,)*
                }
            }

            /// The decimals of its minor unit: 2 for EUR, counted in cents (glossary: Minor
            /// unit, ADR-0019).
            pub fn minor_unit_decimals(&self) -> u32 {
                match self {
                    $(Self::$name => $decimals,)*
                }
            }
        }
    };
}

impl Unit {
    /// The unit with this code, in capitals as ISO 4217 has it, or `None`.
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|unit| unit.code() == code)
    }
}

// ISO 4217, list one, as SIX published it on 2026-09-17 (`docs/stories/
// s-017-choose-the-currency.md`, Source). Without precious metals, funds, accounting units and
// codes for testing. A currency that is replaced stays: what is recorded in it is still true.
currencies! {
    Aed "AED" 2,
    Afn "AFN" 2,
    All "ALL" 2,
    Amd "AMD" 2,
    Aoa "AOA" 2,
    Ars "ARS" 2,
    Aud "AUD" 2,
    Awg "AWG" 2,
    Azn "AZN" 2,
    Bam "BAM" 2,
    Bbd "BBD" 2,
    Bdt "BDT" 2,
    Bhd "BHD" 3,
    Bif "BIF" 0,
    Bmd "BMD" 2,
    Bnd "BND" 2,
    Bob "BOB" 2,
    Brl "BRL" 2,
    Bsd "BSD" 2,
    Btn "BTN" 2,
    Bwp "BWP" 2,
    Byn "BYN" 2,
    Bzd "BZD" 2,
    Cad "CAD" 2,
    Cdf "CDF" 2,
    Chf "CHF" 2,
    Clp "CLP" 0,
    Cny "CNY" 2,
    Cop "COP" 2,
    Crc "CRC" 2,
    Cup "CUP" 2,
    Cve "CVE" 2,
    Czk "CZK" 2,
    Djf "DJF" 0,
    Dkk "DKK" 2,
    Dop "DOP" 2,
    Dzd "DZD" 2,
    Egp "EGP" 2,
    Ern "ERN" 2,
    Etb "ETB" 2,
    Eur "EUR" 2,
    Fjd "FJD" 2,
    Fkp "FKP" 2,
    Gbp "GBP" 2,
    Gel "GEL" 2,
    Ghs "GHS" 2,
    Gip "GIP" 2,
    Gmd "GMD" 2,
    Gnf "GNF" 0,
    Gtq "GTQ" 2,
    Gyd "GYD" 2,
    Hkd "HKD" 2,
    Hnl "HNL" 2,
    Htg "HTG" 2,
    Huf "HUF" 2,
    Idr "IDR" 2,
    Ils "ILS" 2,
    Inr "INR" 2,
    Iqd "IQD" 3,
    Irr "IRR" 2,
    Isk "ISK" 0,
    Jmd "JMD" 2,
    Jod "JOD" 3,
    Jpy "JPY" 0,
    Kes "KES" 2,
    Kgs "KGS" 2,
    Khr "KHR" 2,
    Kmf "KMF" 0,
    Kpw "KPW" 2,
    Krw "KRW" 0,
    Kwd "KWD" 3,
    Kyd "KYD" 2,
    Kzt "KZT" 2,
    Lak "LAK" 2,
    Lbp "LBP" 2,
    Lkr "LKR" 2,
    Lrd "LRD" 2,
    Lsl "LSL" 2,
    Lyd "LYD" 3,
    Mad "MAD" 2,
    Mdl "MDL" 2,
    Mga "MGA" 2,
    Mkd "MKD" 2,
    Mmk "MMK" 2,
    Mnt "MNT" 2,
    Mop "MOP" 2,
    Mru "MRU" 2,
    Mur "MUR" 2,
    Mvr "MVR" 2,
    Mwk "MWK" 2,
    Mxn "MXN" 2,
    Myr "MYR" 2,
    Mzn "MZN" 2,
    Nad "NAD" 2,
    Ngn "NGN" 2,
    Nio "NIO" 2,
    Nok "NOK" 2,
    Npr "NPR" 2,
    Nzd "NZD" 2,
    Omr "OMR" 3,
    Pab "PAB" 2,
    Pen "PEN" 2,
    Pgk "PGK" 2,
    Php "PHP" 2,
    Pkr "PKR" 2,
    Pln "PLN" 2,
    Pyg "PYG" 0,
    Qar "QAR" 2,
    Ron "RON" 2,
    Rsd "RSD" 2,
    Rub "RUB" 2,
    Rwf "RWF" 0,
    Sar "SAR" 2,
    Sbd "SBD" 2,
    Scr "SCR" 2,
    Sdg "SDG" 2,
    Sek "SEK" 2,
    Sgd "SGD" 2,
    Shp "SHP" 2,
    Sle "SLE" 2,
    Sos "SOS" 2,
    Srd "SRD" 2,
    Ssp "SSP" 2,
    Stn "STN" 2,
    Svc "SVC" 2,
    Syp "SYP" 2,
    Szl "SZL" 2,
    Thb "THB" 2,
    Tjs "TJS" 2,
    Tmt "TMT" 2,
    Tnd "TND" 3,
    Top "TOP" 2,
    Try "TRY" 2,
    Ttd "TTD" 2,
    Twd "TWD" 2,
    Tzs "TZS" 2,
    Uah "UAH" 2,
    Ugx "UGX" 0,
    Usd "USD" 2,
    Uyu "UYU" 2,
    Uzs "UZS" 2,
    Ved "VED" 2,
    Ves "VES" 2,
    Vnd "VND" 0,
    Vuv "VUV" 0,
    Wst "WST" 2,
    Xaf "XAF" 0,
    Xcd "XCD" 2,
    Xcg "XCG" 2,
    Xof "XOF" 0,
    Xpf "XPF" 0,
    Yer "YER" 2,
    Zar "ZAR" 2,
    Zmw "ZMW" 2,
    Zwg "ZWG" 2,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(decimals: u32) -> usize {
        Unit::ALL
            .iter()
            .filter(|unit| unit.minor_unit_decimals() == decimals)
            .count()
    }

    /// S-017: the counts its Source gives, so that a line lost in an edit shows.
    #[test]
    fn the_national_currencies_of_iso_4217_are_units() {
        assert_eq!(Unit::ALL.len(), 155);
        assert_eq!((with(2), with(0), with(3)), (132, 16, 7));
        let mut codes: Vec<_> = Unit::ALL.iter().map(Unit::code).collect();
        assert!(codes.is_sorted());
        codes.dedup();
        assert_eq!(codes.len(), 155);
    }

    /// S-017: "Decimals, as ISO 4217 gives them".
    #[test]
    fn a_unit_has_the_decimals_of_its_currency() {
        for (code, decimals) in [("EUR", 2), ("USD", 2), ("JPY", 0), ("KWD", 3)] {
            let unit = Unit::from_code(code).unwrap();
            assert_eq!(unit.code(), code);
            assert_eq!(unit.minor_unit_decimals(), decimals, "{code}");
        }
    }

    /// S-017: "when the currency is not one of the national currencies in ISO 4217, such as
    /// "XAU" (gold) or "ABC"". CHE is a fund, XTS a code for testing.
    #[test]
    fn nothing_else_is_a_unit() {
        for code in [
            "", "XAU", "CHE", "XTS", "XXX", "ABC", "eur", " EUR", "EURO", "€",
        ] {
            assert_eq!(Unit::from_code(code), None, "{code:?}");
        }
    }
}
