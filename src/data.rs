use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Deserialize)]
pub struct FactionInfo {
    pub id: String,
    pub name: String,
    pub short: String,
    pub color: String,
    /// How the faction's soldiers are dressed in the realistic board set (optional; colours `#rrggbb`).
    #[serde(default)]
    pub uniform: Option<UniformDef>,
}

/// Uniform of a faction's rank and file. Every field is optional; missing ones fall back to the
/// faction colour and the art era's defaults.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct UniformDef {
    /// Coat, tunic or jacket.
    #[serde(default)]
    pub coat: Option<String>,
    #[serde(default)]
    pub trousers: Option<String>,
    /// Belts, facings and other trim.
    #[serde(default)]
    pub trim: Option<String>,
    /// Headgear shape: `shako`, `bearskin`, `bicorne`, `kepi`, `cap`, `slouch_hat`, `steel_brim`,
    /// `steel_flared`, `steel_crested`, `spiked`, `wrapped`, `crested`, `pot`, `bare`, `conical`, `hood`.
    #[serde(default)]
    pub headgear: Option<String>,
    #[serde(default)]
    pub headgear_color: Option<String>,
    /// Cut of the coat: `tails`, `jacket`, `greatcoat`, `tunic`.
    #[serde(default)]
    pub coat_style: Option<String>,
    /// Lower legs: `gaiters`, `puttees`, `boots`, `bare`, `trousers`.
    #[serde(default)]
    pub legs: Option<String>,
    /// Body armour colour (mail or cuirass), if worn.
    #[serde(default)]
    pub armour: Option<String>,
    /// Shield shape: `scutum`, `oval`, `round`, `kite`.
    #[serde(default)]
    pub shield: Option<String>,
    #[serde(default)]
    pub shield_color: Option<String>,
    #[serde(default)]
    pub skin: Option<String>,
    #[serde(default)]
    pub hair: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CampaignTheme {
    #[default]
    Land,
    Space,
    Desert,
}

/// Art era for illustrated board sets: picks the costume/vehicle variant of the characters.
/// Set per campaign in `campaign.toml` (`art_era = "..."`); inferred from the years otherwise.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtEra {
    Ancient,
    Gunpowder,
    Industrial,
    SciFi,
    Fantasy,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Deserialize)]
pub struct CampaignMeta {
    pub id: String,
    pub name: String,
    pub era: String,
    pub years: String,
    pub description: String,
    /// Introduction for the campaign start window, addressed to the player as the commander.
    #[serde(default)]
    pub intro: String,
    #[serde(default)]
    pub theme: CampaignTheme,
    #[serde(default)]
    pub art_era: Option<ArtEra>,
    pub player_faction: FactionInfo,
    pub enemy_faction: FactionInfo,
    pub scenarios: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnitClass {
    Infantry,
    EliteInfantry,
    Skirmisher,
    Cavalry,
    Armor,
    Artillery,
    Fortification,
    Naval,
    AntiAir,
    AirFighter,
    AirBomber,
    Transport,
}

impl UnitClass {
    pub fn label(self) -> &'static str {
        match self {
            UnitClass::Infantry => "Piechota",
            UnitClass::EliteInfantry => "Elita",
            UnitClass::Skirmisher => "Tyralierzy",
            UnitClass::Cavalry => "Kawaleria",
            UnitClass::Armor => "Pancerne",
            UnitClass::Artillery => "Artyleria",
            UnitClass::Fortification => "Fortyfikacja",
            UnitClass::Naval => "Flota",
            UnitClass::AntiAir => "Obrona Plot.",
            UnitClass::AirFighter => "Myśliwiec",
            UnitClass::AirBomber => "Bombowiec",
            UnitClass::Transport => "Transport",
        }
    }

    pub fn label_for(self, theme: CampaignTheme) -> &'static str {
        if theme == CampaignTheme::Space {
            return match self {
                UnitClass::Infantry => "Fregata",
                UnitClass::EliteInfantry => "Niszczyciel",
                UnitClass::Skirmisher => "Zwiad/Stealth",
                UnitClass::Cavalry => "Ścigacz",
                UnitClass::Armor => "Pancernik",
                UnitClass::Artillery => "Krążownik",
                UnitClass::Fortification => "Platforma",
                UnitClass::Naval => "Flota",
                UnitClass::AntiAir => "Obrona PDC",
                UnitClass::AirFighter => "Myśliwiec",
                UnitClass::AirBomber => "Bombowiec",
                UnitClass::Transport => "Prom",
            };
        }
        self.label()
    }

    /// Single-width UTF-8 tactical icon representing the unit class.
    pub fn icon(self) -> char {
        match self {
            UnitClass::Infantry => '♟',
            UnitClass::EliteInfantry => '♛',
            UnitClass::Skirmisher => '⌖',
            UnitClass::Cavalry => '♞',
            UnitClass::Armor => '▣',
            UnitClass::Artillery => '✹',
            UnitClass::Fortification => '♜',
            UnitClass::Naval => '⚓',
            UnitClass::AntiAir => '✛',
            UnitClass::AirFighter => '▲',
            UnitClass::AirBomber => '▼',
            UnitClass::Transport => '▤',
        }
    }

    pub fn icon_for(self, theme: CampaignTheme) -> char {
        if theme == CampaignTheme::Space {
            return match self {
                UnitClass::Infantry => '▷',
                UnitClass::EliteInfantry => '◈',
                UnitClass::Skirmisher => '⌖',
                UnitClass::Cavalry => '»',
                UnitClass::Armor => '▣',
                UnitClass::Artillery => '✹',
                UnitClass::Fortification => '╬',
                UnitClass::Naval => '⚓',
                UnitClass::AntiAir => '✛',
                UnitClass::AirFighter => '▲',
                UnitClass::AirBomber => '▼',
                UnitClass::Transport => '▤',
            };
        }
        self.icon()
    }

    pub fn is_foot(self) -> bool {
        matches!(
            self,
            UnitClass::Infantry | UnitClass::EliteInfantry | UnitClass::Skirmisher
        )
    }

    pub fn is_air(self) -> bool {
        matches!(self, UnitClass::AirFighter | UnitClass::AirBomber)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpriteKind {
    MilitiaInfantry,
    LineInfantry,
    EliteGuard,
    Skirmisher,
    LightCavalry,
    LancerCavalry,
    HeavyCavalry,
    FieldArtillery,
    HeavyRifledArtillery,
    HorseArtillery,
    Gunboat,
    RiverIronclad,
    Monitor,
    FortRedoubt,
    CoastalBattery,
    Tank,
    ShieldInfantry,
    ArcherSkirmisher,
    WarElephant,
    AncientGalley,
    Catapult,
    HeavyMonster,
    DwarfAxe,
    ArcaneStaff,
    DarkWraith,
    SpaceCorvette,
    SpaceFrigate,
    SpaceDestroyer,
    SpaceCruiser,
    SpaceDreadnought,
    SpaceStealth,
    SpaceStation,
    FighterPlane,
    BomberPlane,
    AntiAirGun,
    AircraftCarrier,
    TruckTransport,
    HalftrackTransport,
    // Iconic sci-fi ground, air, and space sprites
    SciFiTrooper,
    ArmoredTrooper,
    EnergyBlade,
    SpeederBike,
    HoverTank,
    LightWalker,
    HeavyWalker,
    IonCannon,
    HoverTransport,
    StarFighterX,
    StarBomber,
    TwinPodFighter,
    AssaultShuttle,
    BlockadeRunner,
    OrganicCruiser,
    WedgeDestroyer,
    BattleStation,
    // Iconic Clone Wars era sci-fi sprites
    BattleDroid,
    HeavyDroid,
    DroidTankAAT,
    DroidFighter,
    RingBattleship,
    SixLegWalker,
    GunshipLAAT,
    DeltaFighter,
    TwinBridgeCruiser,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Deserialize)]
pub struct UnitType {
    pub id: String,
    pub name: String,
    pub short: String,
    pub faction: String,
    pub class: UnitClass,
    #[serde(default)]
    pub sprite: Option<SpriteKind>,
    pub cost: i32,
    pub movement: i32,
    pub spotting: i32,
    pub range: i32,
    pub ammo: i32,
    /// Optional fuel capacity (0 = unlimited; air units typically 25–50).
    #[serde(default)]
    pub fuel: i32,
    pub soft_attack: i32,
    pub hard_attack: i32,
    /// Attack power against airborne targets (0 = cannot actively engage air unless overridden).
    #[serde(default)]
    pub air_attack: i32,
    pub defense: i32,
    pub close_defense: i32,
    /// Defense against air attacks (if omitted, defaults to `defense` at runtime via `effective_air_defense()`).
    #[serde(default)]
    pub air_defense: Option<i32>,
    pub initiative: i32,
    #[serde(default)]
    pub is_hard_target: bool,
    #[serde(default = "default_true")]
    pub can_capture: bool,
    #[serde(default)]
    pub aura_bonus: i32,
    /// True for naval aircraft carriers that act as mobile airfields for carrier-capable aircraft.
    #[serde(default)]
    pub is_carrier: bool,
    /// True for carrier-capable aircraft (can refuel/rearm/repair at carriers as well as land airfields).
    #[serde(default)]
    pub carrier_capable: bool,
    /// True for Engineer / Sapper units: ignore enemy entrenchment & Rugged Defense, strip -2 entrenchment,
    /// +3 vs Fortifications, and act as a pontoon bridge for friendly ground units when standing on a River hex.
    #[serde(default)]
    pub is_engineer: bool,
    /// Optional earliest historical year this unit type becomes available for purchase/upgrade.
    #[serde(default)]
    pub available_from_year: Option<i32>,
    #[serde(default)]
    pub upgrades_to: Vec<String>,
    /// Optional iconic look for illustrated board sets (e.g. the storybook set): a figure kind
    /// from the set's catalogue plus colours. Lets a campaign dress a unit as a recognisable
    /// character or machine without the engine knowing anything about the setting.
    #[serde(default)]
    pub figure: Option<FigureDef>,
    #[serde(default)]
    pub description: String,
}

impl UnitType {
    /// Returns true if this unit supports multi-step Recon Move (skirmishers and light recon cavalry).
    pub fn has_recon_move(&self) -> bool {
        self.class == UnitClass::Skirmisher
            || (self.class == UnitClass::Cavalry && self.spotting >= 4)
    }

    pub fn is_air(&self) -> bool {
        self.class.is_air()
    }

    pub fn is_transport(&self) -> bool {
        self.class == UnitClass::Transport
    }

    /// True if this unit class can be assigned an organic transport (foot infantry or towed guns).
    pub fn can_have_transport(&self) -> bool {
        matches!(
            self.class,
            UnitClass::Infantry
                | UnitClass::EliteInfantry
                | UnitClass::Skirmisher
                | UnitClass::Artillery
                | UnitClass::AntiAir
        )
    }

    /// True for towed weapons (Artillery / AntiAir) that cannot fire on the same turn after moving on transport.
    pub fn is_towed_gun(&self) -> bool {
        matches!(self.class, UnitClass::Artillery | UnitClass::AntiAir)
    }

    /// True if this unit type is available in the given scenario year (always true if unconstrained).
    pub fn is_available_in_year(&self, year: Option<i32>) -> bool {
        match (self.available_from_year, year) {
            (Some(req), Some(cur)) => cur >= req,
            _ => true,
        }
    }

    pub fn effective_air_defense(&self) -> i32 {
        self.air_defense.unwrap_or(self.defense)
    }

    /// True if this unit can actively initiate an attack against an airborne target.
    /// Ground infantry/armor may still defend against air via `air_defense` (and even retaliate if `air_attack > 0`),
    /// but only aircraft, AntiAir units, or naval vessels with `air_attack > 0` can actively target air units.
    pub fn can_actively_attack_air(&self) -> bool {
        self.air_attack > 0
            && matches!(
                self.class,
                UnitClass::AirFighter | UnitClass::AirBomber | UnitClass::AntiAir | UnitClass::Naval
            )
    }
}

/// Iconic look of a unit for illustrated sets. Colours are `#rrggbb`; unused ones may be omitted.
#[derive(Debug, Clone, Deserialize)]
pub struct FigureDef {
    pub kind: String,
    /// Main colour (robe, armour, hull, skin…).
    #[serde(default)]
    pub main: Option<String>,
    /// Secondary colour (tunic, markings, trim…).
    #[serde(default)]
    pub trim: Option<String>,
    /// Accent colour (blade, glow, eyes, stripes…).
    #[serde(default)]
    pub accent: Option<String>,
    /// Hair or beard colour, when the figure has any.
    #[serde(default)]
    pub hair: Option<String>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize)]
pub struct UnitsFile {
    pub units: Vec<UnitType>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerrainType {
    Clear,
    Forest,
    Hill,
    Mountain,
    Town,
    City,
    Fort,
    River,
    Bridge,
    Swamp,
    Road,
    Water,
    Airfield,
}

impl TerrainType {
    pub fn from_char(c: char) -> Self {
        match c {
            '.' => TerrainType::Clear,
            'f' => TerrainType::Forest,
            'h' => TerrainType::Hill,
            'm' => TerrainType::Mountain,
            't' => TerrainType::Town,
            'C' => TerrainType::City,
            'F' => TerrainType::Fort,
            'r' => TerrainType::River,
            '=' => TerrainType::Bridge,
            's' => TerrainType::Swamp,
            '+' => TerrainType::Road,
            '~' => TerrainType::Water,
            'A' => TerrainType::Airfield,
            _ => TerrainType::Clear,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            TerrainType::Clear => "Równina",
            TerrainType::Forest => "Las",
            TerrainType::Hill => "Wzgórze",
            TerrainType::Mountain => "Góry",
            TerrainType::Town => "Miasteczko",
            TerrainType::City => "Miasto",
            TerrainType::Fort => "Fort/Reduta",
            TerrainType::River => "Rzeka",
            TerrainType::Bridge => "Most",
            TerrainType::Swamp => "Bagno",
            TerrainType::Road => "Trakt",
            TerrainType::Water => "Woda",
            TerrainType::Airfield => "Lotnisko",
        }
    }

    pub fn name_for(self, theme: CampaignTheme) -> &'static str {
        if theme == CampaignTheme::Space {
            return match self {
                TerrainType::Clear => "Otwarta Przestrzeń",
                TerrainType::Forest => "Pas Asteroid",
                TerrainType::Hill => "Mgławica Pyłowa",
                TerrainType::Mountain => "Planetoida / Gruz",
                TerrainType::Town => "Stacja Orbitalna",
                TerrainType::City => "Kolonia / Węzeł",
                TerrainType::Fort => "Baza Bojowa Railgun",
                TerrainType::River => "Pas Min / Radiacji",
                TerrainType::Bridge => "Korytarz Przelotowy",
                TerrainType::Swamp => "Pole Zakłóceń",
                TerrainType::Road => "Szlak Trajektorii",
                TerrainType::Water => "Głęboka Pustka",
                TerrainType::Airfield => "Hangary / Dok Skrzydła",
            };
        }
        if theme == CampaignTheme::Desert {
            return match self {
                TerrainType::Clear => "Pustynia",
                TerrainType::Forest => "Oaza / Busz",
                TerrainType::Hill => "Wydmy / Wadi",
                TerrainType::Mountain => "Skały / Masyw",
                TerrainType::Town => "Osada",
                TerrainType::City => "Miasto",
                TerrainType::Fort => "Fort Pustynny",
                TerrainType::River => "Rzeka / Kanał",
                TerrainType::Bridge => "Most / Przeprawa",
                TerrainType::Swamp => "Słone Bagno",
                TerrainType::Road => "Szlak / Kolej",
                TerrainType::Water => "Morze",
                TerrainType::Airfield => "Lotnisko Pol.",
            };
        }
        self.name()
    }

    /// Expressive emoji icon (with trailing spacing) for the Inspector panel.
    pub fn inspector_icon(self) -> &'static str {
        match self {
            TerrainType::Clear => "🌿 ",
            TerrainType::Forest => "🌲 ",
            TerrainType::Hill => "⛰  ",
            TerrainType::Mountain => "🏔  ",
            TerrainType::Town => "🏘  ",
            TerrainType::City => "🏙  ",
            TerrainType::Fort => "🏰 ",
            TerrainType::River => "🌊 ",
            TerrainType::Bridge => "🌉 ",
            TerrainType::Swamp => "🪴 ",
            TerrainType::Road => "🛣  ",
            TerrainType::Water => "🌊 ",
            TerrainType::Airfield => "✈  ",
        }
    }

    pub fn inspector_icon_for(self, theme: CampaignTheme) -> &'static str {
        if theme == CampaignTheme::Space {
            return match self {
                TerrainType::Clear => "🌌 ",
                TerrainType::Forest => "☄  ",
                TerrainType::Hill => "🌫  ",
                TerrainType::Mountain => "⚫ ",
                TerrainType::Town => "🛰  ",
                TerrainType::City => "🪐 ",
                TerrainType::Fort => "🛡  ",
                TerrainType::River => "☢  ",
                TerrainType::Bridge => "🚪 ",
                TerrainType::Swamp => "🌀 ",
                TerrainType::Road => "⚡ ",
                TerrainType::Water => "🌑 ",
                TerrainType::Airfield => "✈  ",
            };
        }
        if theme == CampaignTheme::Desert {
            return match self {
                TerrainType::Clear => "🏜  ",
                TerrainType::Forest => "🌴 ",
                TerrainType::Hill => "⛰  ",
                TerrainType::Mountain => "🪨 ",
                TerrainType::Town => "🕌 ",
                TerrainType::City => "🏙  ",
                TerrainType::Fort => "🏰 ",
                TerrainType::River => "🌊 ",
                TerrainType::Bridge => "🌉 ",
                TerrainType::Swamp => "🪴 ",
                TerrainType::Road => "🛤  ",
                TerrainType::Water => "⚓ ",
                TerrainType::Airfield => "✈  ",
            };
        }
        self.inspector_icon()
    }

    /// Movement cost for a given unit class; None means impassable.
    pub fn move_cost(self, class: UnitClass) -> Option<i32> {
        if class == UnitClass::Fortification {
            return None;
        }
        if class.is_air() {
            return Some(1);
        }
        if class == UnitClass::Naval {
            return match self {
                TerrainType::Water => Some(1),
                TerrainType::River | TerrainType::Bridge => Some(2),
                _ => None,
            };
        }
        match self {
            TerrainType::Water => None,
            TerrainType::Mountain => {
                if class == UnitClass::Skirmisher {
                    Some(3)
                } else {
                    None
                }
            }
            TerrainType::Road | TerrainType::Bridge | TerrainType::Airfield => Some(1),
            TerrainType::Clear => Some(1),
            TerrainType::Town | TerrainType::City | TerrainType::Fort => Some(1),
            TerrainType::Hill => Some(2),
            TerrainType::Forest => {
                if class == UnitClass::Skirmisher {
                    Some(1)
                } else if class.is_foot() {
                    Some(2)
                } else {
                    Some(3)
                }
            }
            TerrainType::River => {
                if matches!(
                    class,
                    UnitClass::Artillery | UnitClass::Armor | UnitClass::AntiAir | UnitClass::Transport
                ) {
                    None
                } else {
                    Some(2)
                }
            }
            TerrainType::Swamp => {
                if class == UnitClass::Skirmisher {
                    Some(2)
                } else if class.is_foot() {
                    Some(3)
                } else {
                    Some(4)
                }
            }
        }
    }

    /// Defense bonus added to defending unit.
    pub fn defense_bonus(self) -> i32 {
        match self {
            TerrainType::Clear | TerrainType::Road | TerrainType::Bridge => 0,
            TerrainType::River => -2, // Crossing river is dangerous
            TerrainType::Swamp => 1,
            TerrainType::Forest => 2,
            TerrainType::Hill => 2,
            TerrainType::Town => 3,
            TerrainType::City => 4,
            TerrainType::Fort => 5,
            TerrainType::Mountain => 4,
            TerrainType::Water | TerrainType::Airfield => 0,
        }
    }

    /// Whether close-defense stat is used instead of regular defense (like Panzer General).
    pub fn is_close_terrain(self) -> bool {
        matches!(
            self,
            TerrainType::Forest | TerrainType::Town | TerrainType::City | TerrainType::Fort | TerrainType::Swamp
        )
    }

    /// Whether this terrain blocks line of sight for hexes behind it.
    pub fn blocks_los(self) -> bool {
        matches!(self, TerrainType::Forest | TerrainType::Mountain | TerrainType::City)
    }

    /// Max entrenchment allowed on this terrain.
    pub fn max_entrenchment(self) -> i32 {
        match self {
            TerrainType::Clear
            | TerrainType::Road
            | TerrainType::Bridge
            | TerrainType::River
            | TerrainType::Water
            | TerrainType::Airfield => 1,
            TerrainType::Swamp => 2,
            TerrainType::Forest | TerrainType::Hill => 3,
            TerrainType::Town => 4,
            TerrainType::City | TerrainType::Mountain => 5,
            TerrainType::Fort => 6,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Weather {
    #[default]
    Clear,
    Overcast,
    Rain,
    Mud,
    Snow,
}

impl Weather {
    pub fn label(self) -> &'static str {
        match self {
            Weather::Clear => "Słonecznie",
            Weather::Overcast => "Pochmurno",
            Weather::Rain => "Deszcz",
            Weather::Mud => "Błoto",
            Weather::Snow => "Śnieg",
        }
    }

    pub fn label_for(self, theme: CampaignTheme) -> &'static str {
        if theme == CampaignTheme::Space {
            return match self {
                Weather::Clear => "Czyste Skanery",
                Weather::Overcast => "Zakłócenia",
                Weather::Rain => "Burza Słoneczna",
                Weather::Mud => "Fala Grawitac.",
                Weather::Snow => "Mikrometeory",
            };
        }
        self.label()
    }

    pub fn icon(self) -> &'static str {
        match self {
            Weather::Clear => "☀  ",
            Weather::Overcast => "☁  ",
            Weather::Rain => "🌧  ",
            Weather::Mud => "🟤 ",
            Weather::Snow => "❄  ",
        }
    }

    pub fn icon_for(self, theme: CampaignTheme) -> &'static str {
        if theme == CampaignTheme::Space {
            return match self {
                Weather::Clear => "✨ ",
                Weather::Overcast => "📡 ",
                Weather::Rain => "☀  ",
                Weather::Mud => "🌀 ",
                Weather::Snow => "☄  ",
            };
        }
        self.icon()
    }

    pub fn spotting_penalty(self) -> i32 {
        match self {
            Weather::Clear | Weather::Mud => 0,
            Weather::Overcast | Weather::Rain | Weather::Snow => 1,
        }
    }

    pub fn attack_penalty(self) -> i32 {
        match self {
            Weather::Clear | Weather::Overcast => 0,
            Weather::Rain | Weather::Mud | Weather::Snow => 1,
        }
    }

    pub fn extra_move_cost(self, terrain: TerrainType, class: UnitClass) -> i32 {
        if matches!(
            terrain,
            TerrainType::Road | TerrainType::Bridge | TerrainType::Town | TerrainType::City | TerrainType::Fort
        ) {
            return 0;
        }
        match self {
            Weather::Clear | Weather::Overcast => 0,
            Weather::Rain => {
                if matches!(
                    class,
                    UnitClass::Artillery | UnitClass::Armor | UnitClass::Naval | UnitClass::Transport
                ) {
                    1
                } else {
                    0
                }
            }
            Weather::Mud => {
                if matches!(
                    class,
                    UnitClass::Artillery | UnitClass::Armor | UnitClass::Cavalry | UnitClass::Transport
                ) || terrain == TerrainType::Swamp
                {
                    1
                } else {
                    0
                }
            }
            Weather::Snow => 1,
        }
    }

    pub fn next_forecast(self, roll: u64) -> Weather {
        let r = roll % 100;
        match self {
            Weather::Clear => {
                if r < 68 {
                    Weather::Clear
                } else if r < 88 {
                    Weather::Overcast
                } else {
                    Weather::Rain
                }
            }
            Weather::Overcast => {
                if r < 45 {
                    Weather::Clear
                } else if r < 78 {
                    Weather::Overcast
                } else {
                    Weather::Rain
                }
            }
            Weather::Rain => {
                if r < 35 {
                    Weather::Mud
                } else if r < 65 {
                    Weather::Overcast
                } else if r < 88 {
                    Weather::Rain
                } else {
                    Weather::Clear
                }
            }
            Weather::Mud => {
                if r < 45 {
                    Weather::Overcast
                } else if r < 75 {
                    Weather::Clear
                } else {
                    Weather::Mud
                }
            }
            Weather::Snow => {
                if r < 60 {
                    Weather::Snow
                } else if r < 85 {
                    Weather::Overcast
                } else {
                    Weather::Clear
                }
            }
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct ObjectiveDef {
    pub col: i32,
    pub row: i32,
    pub name: String,
    pub owner: String,
    #[serde(default)]
    pub is_victory_hex: bool,
    #[serde(default)]
    pub is_deploy_hex: bool,
    #[serde(default = "default_prestige_bonus")]
    pub prestige_bonus: i32,
}

fn default_prestige_bonus() -> i32 {
    50
}

#[derive(Debug, Clone, Deserialize)]
pub struct UnitPlacement {
    pub unit_type: String,
    pub faction: String,
    pub col: i32,
    pub row: i32,
    #[serde(default)]
    pub name: String,
    #[serde(default = "default_strength")]
    pub strength: i32,
    #[serde(default)]
    pub experience: i32,
    #[serde(default)]
    pub entrenchment: i32,
    #[serde(default = "default_true")]
    pub is_core: bool,
    #[serde(default)]
    pub transport: Option<String>,
    #[serde(default)]
    pub embarked: bool,
}

fn default_strength() -> i32 {
    10
}

#[derive(Debug, Clone, Deserialize)]
pub struct ReinforcementDef {
    pub turn: u32,
    pub unit_type: String,
    pub faction: String,
    pub col: i32,
    pub row: i32,
    #[serde(default)]
    pub name: String,
    #[serde(default = "default_strength")]
    pub strength: i32,
    #[serde(default)]
    pub experience: i32,
    #[serde(default)]
    pub is_core: bool,
    #[serde(default)]
    pub message: String,
    #[serde(default)]
    pub transport: Option<String>,
    #[serde(default)]
    pub embarked: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct WeatherEventDef {
    pub turn: u32,
    pub weather: Weather,
    #[serde(default)]
    pub message: String,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Deserialize)]
pub struct ScenarioDef {
    pub id: String,
    pub name: String,
    pub date: String,
    pub location: String,
    pub briefing: String,
    #[serde(default)]
    pub historical_note: String,
    pub max_turns: u32,
    pub major_victory_turns: u32,
    pub player_prestige: i32,
    pub enemy_prestige: i32,
    #[serde(default = "default_turn_prestige")]
    pub prestige_per_turn: i32,
    #[serde(default)]
    pub weather: Weather,
    #[serde(default = "default_true")]
    pub weather_changes: bool,
    #[serde(default)]
    pub weather_events: Vec<WeatherEventDef>,
    #[serde(default)]
    pub next_on_major: Option<String>,
    #[serde(default)]
    pub next_on_minor: Option<String>,
    /// Optional per-scenario visual theme override (e.g. a space battle or desert planet inside a mixed campaign).
    #[serde(default)]
    pub theme: Option<CampaignTheme>,
    /// If false (e.g. a pure naval or space battle), the player's land Core Army rests safely off-map
    /// and is preserved intact into the next scenario while the player commands scenario auxiliary forces.
    #[serde(default = "default_true")]
    pub deploy_core_army: bool,
    pub map: Vec<String>,
    pub objectives: Vec<ObjectiveDef>,
    pub units: Vec<UnitPlacement>,
    #[serde(default)]
    pub reinforcements: Vec<ReinforcementDef>,
}

impl ScenarioDef {
    /// Extracts the 4-digit calendar year from `self.date` (e.g. "23 VIII 1914" -> Some(1914)).
    pub fn year(&self) -> Option<i32> {
        for tok in self.date.split(|c: char| !c.is_ascii_digit()) {
            if tok.len() == 4 {
                if let Ok(y) = tok.parse::<i32>() {
                    return Some(y);
                }
            }
        }
        None
    }
}

fn default_turn_prestige() -> i32 {
    30
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct LoadedCampaign {
    pub dir: PathBuf,
    pub meta: CampaignMeta,
    pub unit_types: HashMap<String, UnitType>,
    pub unit_list: Vec<UnitType>,
    pub scenarios: Vec<ScenarioDef>,
}

impl CampaignMeta {
    /// Art era for a scenario of this campaign: explicit `art_era`, else space scenarios are sci-fi,
    /// else inferred from the campaign's starting year.
    pub fn art_era_for(&self, sc: &ScenarioDef) -> ArtEra {
        if let Some(e) = self.art_era {
            return e;
        }
        if sc.theme.unwrap_or(self.theme) == CampaignTheme::Space {
            return ArtEra::SciFi;
        }
        match self.chronological_sort_key().0 {
            y if y < 1400 => ArtEra::Ancient,
            y if y < 1870 => ArtEra::Gunpowder,
            y if y < 2100 => ArtEra::Industrial,
            _ => ArtEra::SciFi,
        }
    }

    /// Parses the starting year from `self.years` (handling BC / p.n.e. as negative) for chronological sorting.
    pub fn chronological_sort_key(&self) -> (i32, String) {
        let lower = self.years.to_lowercase();
        let is_bc = lower.contains("p.n.e") || lower.contains("bc");
        let first_num = self
            .years
            .split(|c: char| !c.is_ascii_digit())
            .find(|s| !s.is_empty())
            .and_then(|s| s.parse::<i32>().ok())
            .unwrap_or(i32::MAX);
        let year = if is_bc { -first_num } else { first_num };
        (year, self.name.clone())
    }
}

pub fn load_all_campaigns(root: &Path) -> Result<Vec<LoadedCampaign>> {
    let mut campaigns = Vec::new();
    if !root.exists() {
        return Ok(campaigns);
    }

    let mut entries: Vec<PathBuf> = fs::read_dir(root)
        .with_context(|| format!("Nie można odczytać katalogu kampanii: {}", root.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_dir())
        .collect();
    entries.sort();

    for dir in entries {
        let meta_path = dir.join("campaign.toml");
        if !meta_path.exists() {
            continue;
        }
        campaigns.push(load_campaign(&dir)?);
    }
    campaigns.sort_by_key(|c| c.meta.chronological_sort_key());
    Ok(campaigns)
}

/// Rejects scenarios that reference unknown unit/transport types, which would otherwise
/// panic deep inside the engine (`GameState::unit_type`) in the middle of a battle.
fn validate_scenario(sc: &ScenarioDef, unit_types: &HashMap<String, UnitType>) -> Result<()> {
    if sc.map.is_empty() {
        anyhow::bail!("scenariusz '{}' ma pustą mapę", sc.id);
    }
    let check = |kind: &str, id: &str| -> Result<()> {
        if unit_types.contains_key(id) {
            Ok(())
        } else {
            anyhow::bail!("scenariusz '{}': nieznany typ {} '{}'", sc.id, kind, id)
        }
    };
    let height = sc.map.len() as i32;
    let width = sc.map.iter().map(|r| r.chars().count()).max().unwrap_or(0) as i32;
    let in_map = |what: &str, col: i32, row: i32| -> Result<()> {
        if col >= 0 && row >= 0 && col < width && row < height {
            Ok(())
        } else {
            anyhow::bail!(
                "scenariusz '{}': {} poza mapą ({}, {}) — mapa ma {}×{}",
                sc.id, what, col, row, width, height
            )
        }
    };
    for o in &sc.objectives {
        in_map(&format!("cel '{}'", o.name), o.col, o.row)?;
    }
    for u in &sc.units {
        in_map(&format!("jednostka '{}'", u.unit_type), u.col, u.row)?;
        check("jednostki", &u.unit_type)?;
        if let Some(tr) = &u.transport {
            check("transportu", tr)?;
        }
    }
    for r in &sc.reinforcements {
        check("jednostki (posiłki)", &r.unit_type)?;
        if let Some(tr) = &r.transport {
            check("transportu (posiłki)", tr)?;
        }
    }
    Ok(())
}

pub fn load_campaign(dir: &Path) -> Result<LoadedCampaign> {
    let meta_str = fs::read_to_string(dir.join("campaign.toml"))
        .with_context(|| format!("Błąd odczytu campaign.toml w {}", dir.display()))?;
    let meta: CampaignMeta = toml::from_str(&meta_str)
        .with_context(|| format!("Błąd parsowania campaign.toml w {}", dir.display()))?;

    let units_str = fs::read_to_string(dir.join("units.toml"))
        .with_context(|| format!("Błąd odczytu units.toml w {}", dir.display()))?;
    let units_file: UnitsFile = toml::from_str(&units_str)
        .with_context(|| format!("Błąd parsowania units.toml w {}", dir.display()))?;

    let mut unit_types = HashMap::new();
    for u in &units_file.units {
        unit_types.insert(u.id.clone(), u.clone());
    }

    let mut scenarios = Vec::new();
    for sc_file in &meta.scenarios {
        let sc_path = dir.join("scenarios").join(sc_file);
        let sc_str = fs::read_to_string(&sc_path)
            .with_context(|| format!("Błąd odczytu scenariusza {}", sc_path.display()))?;
        let sc: ScenarioDef = toml::from_str(&sc_str)
            .with_context(|| format!("Błąd parsowania scenariusza {}", sc_path.display()))?;
        validate_scenario(&sc, &unit_types)
            .with_context(|| format!("Błędny scenariusz {}", sc_path.display()))?;
        scenarios.push(sc);
    }

    for u in &units_file.units {
        for target in &u.upgrades_to {
            if !unit_types.contains_key(target) {
                anyhow::bail!(
                    "units.toml w {}: jednostka '{}' ma nieznany cel ulepszenia '{}'",
                    dir.display(),
                    u.id,
                    target
                );
            }
        }
    }

    Ok(LoadedCampaign {
        dir: dir.to_path_buf(),
        meta,
        unit_types,
        unit_list: units_file.units,
        scenarios,
    })
}
