// =============================================================================
// EH3D-PHOENIX-LASER - src/grblset.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
// EH3D-PHOENIX-LASER - the settings of the controller, read from a saved listing.
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D). GPL-3.0-or-later.
//! A GRBL controller lists its settings (`$$`) as lines such as `$32=1`. A person saves that listing to a file and this module compares it with what a program assumes: whether the laser mode
//! is on, whether the value of full power is the one the program was written for, the least power, the units, the travel and the speeds. Nothing here opens a port or talks to a machine, and
//! nothing is ever written to a controller. A value that the listing does not give is unknown, and unknown counts as unsafe for the two settings that decide the power of the beam.

use crate::lang::{fill, Lang};
use std::collections::BTreeMap;

/// A listing larger than this is not read.
pub const MAX_DUMP_BYTES: usize = 64 * 1024;

/// The settings of a listing, by their number.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Dump {
    values: BTreeMap<u32, f64>,
}

impl Dump {
    pub fn get(&self, number: u32) -> Option<f64> {
        self.values.get(&number).copied()
    }

    /// The settings in the order of their number.
    pub fn iter(&self) -> impl Iterator<Item = (u32, f64)> + '_ {
        self.values.iter().map(|(n, v)| (*n, *v))
    }

    pub fn len(&self) -> usize {
        self.values.len()
    }

    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    /// How the controller says that it moves: the acceleration and the top speed it lists. Each is the slower of its two axes (`$120` and `$121`, `$110` and `$111`), and one that is not
    /// listed for both axes, or is not a value the program works with, is not guessed.
    pub fn motion(&self) -> Motion {
        let slower = |x: u32, y: u32| match (self.get(x), self.get(y)) {
            (Some(a), Some(b)) => Some(a.min(b)).filter(|v| (1.0..=100_000.0).contains(v)),
            _ => None,
        };
        Motion {
            accel_mm_s2: slower(120, 121),
            max_rate_mm_min: slower(110, 111),
        }
    }
}

/// What a controller lists of how fast it moves, as the time of a program is worked out with it.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Motion {
    /// The acceleration (mm/s2): the slower of `$120` and `$121`.
    pub accel_mm_s2: Option<f64>,
    /// The top speed, which is the speed of the rapid moves (mm/min): the slower of `$110` and `$111`.
    pub max_rate_mm_min: Option<f64>,
}

/// Reads a saved listing. Lines such as `$32=1` or `$32=1 (laser mode)` are the settings; every other line (`ok`, the version, the start-up blocks `$N0=`) is left alone. A value that is not a
/// number, or a setting given twice with two values, is an error with the number of its line.
pub fn parse(text: &str) -> Result<Dump, String> {
    if text.len() > MAX_DUMP_BYTES {
        return Err(format!(
            "the listing of the settings is larger than {MAX_DUMP_BYTES} bytes"
        ));
    }
    let mut dump = Dump::default();
    for (n, raw) in text.trim_start_matches('\u{feff}').lines().enumerate() {
        let line = n + 1;
        let Some((key, rest)) = raw.trim().strip_prefix('$').and_then(|t| t.split_once('=')) else {
            continue;
        };
        let Ok(number) = key.trim().parse::<u32>() else {
            continue;
        };
        let value = rest
            .split(|c: char| c.is_whitespace() || c == '(')
            .find(|w| !w.is_empty())
            .unwrap_or("");
        let value = value
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
            .ok_or_else(|| format!("line {line}: the value of ${number} is not a number"))?;
        if let Some(before) = dump.values.insert(number, value) {
            if before != value {
                return Err(format!(
                    "line {line}: ${number} is given twice, as {before} and as {value}"
                ));
            }
        }
    }
    if dump.is_empty() {
        return Err(
            "no setting such as $32=1 was found: save what the controller answers to $$"
                .to_string(),
        );
    }
    Ok(dump)
}

/// Why a setting that changed matters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weight {
    /// It decides the beam: the laser mode and the values of full and least power.
    Beam,
    /// It decides where the head goes and how: limits, homing, steps, speeds, acceleration, travel and units.
    Motion,
    /// Anything else.
    Other,
}

/// The weight of a setting by its number.
pub fn weight(number: u32) -> Weight {
    match number {
        30..=32 => Weight::Beam,
        3 | 13 | 20..=27 | 100..=102 | 110..=112 | 120..=122 | 130..=132 => Weight::Motion,
        _ => Weight::Other,
    }
}

/// A setting that two listings do not give alike; `None` is a setting the listing does not give.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Change {
    pub number: u32,
    pub before: Option<f64>,
    pub after: Option<f64>,
}

/// What differs between an older listing and a newer one: the settings of the beam first, then the ones of motion, then the rest, each group by number.
pub fn changes(before: &Dump, after: &Dump) -> Vec<Change> {
    let mut numbers: Vec<u32> = before
        .values
        .keys()
        .chain(after.values.keys())
        .copied()
        .collect();
    numbers.sort_unstable();
    numbers.dedup();
    let mut out: Vec<Change> = numbers
        .into_iter()
        .map(|n| Change {
            number: n,
            before: before.get(n),
            after: after.get(n),
        })
        .filter(|c| c.before != c.after)
        .collect();
    out.sort_by_key(|c| (weight(c.number) as u8, c.number));
    out
}

/// The sentences of a comparison, in the order of [`Lang::ALL`]: nothing changed, the heading, not listed, the beam, the motion.
const CHANGE_WORDS: [[&str; 8]; 5] = [
    [
        "no setting changed between the two listings",
        "ningún ajuste cambió entre los dos listados",
        "zwischen den beiden Listen hat sich keine Einstellung geändert",
        "aucun réglage n'a changé entre les deux listes",
        "nessuna impostazione è cambiata tra i due elenchi",
        "二つの一覧の間で変わった設定はありません",
        "两份列表之间没有设置发生变化",
        "nenhuma definição mudou entre as duas listagens",
    ],
    [
        "changed since the older listing",
        "cambios respecto al listado anterior",
        "Änderungen gegenüber der älteren Liste",
        "changements par rapport à l'ancienne liste",
        "modifiche rispetto all'elenco precedente",
        "以前の一覧からの変更",
        "与旧列表相比的变化",
        "alterações em relação à listagem anterior",
    ],
    [
        "not listed",
        "no listado",
        "nicht aufgeführt",
        "non listé",
        "non elencato",
        "記載なし",
        "未列出",
        "não listado",
    ],
    [
        "decides the beam",
        "decide el haz",
        "bestimmt den Strahl",
        "décide du faisceau",
        "decide il fascio",
        "ビームに関わります",
        "影响光束",
        "decide o feixe",
    ],
    [
        "decides the motion",
        "decide el movimiento",
        "bestimmt die Bewegung",
        "décide du mouvement",
        "decide il movimento",
        "動きに関わります",
        "影响运动",
        "decide o movimento",
    ],
];

/// The comparison as lines to read: a heading and one line for each change (`!!` for the beam, `!` for motion), or one line saying that nothing changed.
pub fn changes_text(list: &[Change], lang: Lang) -> Vec<String> {
    let at = Lang::ALL.iter().position(|l| *l == lang).unwrap_or(0);
    let word = |row: usize| CHANGE_WORDS[row][at];
    if list.is_empty() {
        return vec![word(0).to_string()];
    }
    let mut out = vec![format!("{}:", word(1))];
    for c in list {
        let value = |v: Option<f64>| v.map_or_else(|| word(2).to_string(), |v| v.to_string());
        let (mark, why) = match weight(c.number) {
            Weight::Beam => ("!!", Some(word(3))),
            Weight::Motion => ("! ", Some(word(4))),
            Weight::Other => ("--", None),
        };
        let why = why.map_or_else(String::new, |w| format!(" ({w})"));
        out.push(format!(
            "{mark} ${}: {} -> {}{why}",
            c.number,
            value(c.before),
            value(c.after)
        ));
    }
    out
}

/// What a program assumes of the controller.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Expect {
    /// The `S` that is full power.
    pub s_max: u32,
    /// The size of the bed (mm), when it is known.
    pub bed_mm: Option<(f64, f64)>,
    /// The highest feed of the program (mm/min), when there is a program.
    pub max_feed_mm_min: Option<f64>,
    /// How far (mm) from the true arc the check reads the pieces of an arc, when there is a program that has arcs.
    pub arc_tolerance_mm: Option<f64>,
}

/// How many times coarser than the `$12` of the controller the check of a program may read its arcs before it is said; the same factor holds the other way round (see `arc_side`).
pub const ARC_COARSER_FACTOR: f64 = 10.0;

/// Which way the tolerance of the check of the arcs lies from the `$12` of the controller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArcSide {
    /// Within the factor of the controller, either way: nothing to say.
    Close,
    /// More than the factor coarser than the controller.
    Coarse,
    /// More than the factor finer than the controller.
    Fine,
}

/// Compares the tolerance of the check of the arcs with the `$12` of the controller by the factor `ARC_COARSER_FACTOR` in both directions. Exactly the factor is still close, and a value that is not
/// a positive finite number is never judged (nothing is guessed from it).
pub fn arc_side(check_mm: f64, controller_mm: f64) -> ArcSide {
    let ok = |v: f64| v.is_finite() && v > 0.0;
    if !ok(check_mm) || !ok(controller_mm) {
        ArcSide::Close
    } else if check_mm > controller_mm * ARC_COARSER_FACTOR {
        ArcSide::Coarse
    } else if check_mm * ARC_COARSER_FACTOR < controller_mm {
        ArcSide::Fine
    } else {
        ArcSide::Close
    }
}

/// What a comparison found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    LaserModeOff,
    LaserModeUnknown,
    SMaxDiffers,
    /// The full power differs and the settings say that this is only a warning (`s_max_mismatch_warns`).
    SMaxDiffersAllowed,
    SMaxUnknown,
    MinPower,
    Inches,
    BedSmaller,
    SpeedLower,
    /// The soft limits are off while homing is on, so the position is known and nothing keeps the head inside the travel.
    SoftLimitsOff,
    /// The soft limits are on while homing is off, so they judge a position that is only the one of the power-up.
    SoftLimitsNoHoming,
    /// The check of a program that has arcs reads them much coarser than the controller cuts them (`$12`).
    ArcCoarse,
    /// The check of a program that has arcs reads them much finer than the controller cuts them (`$12`): the machine may stray more from the true arc than the check looked at.
    ArcFine,
}

impl Kind {
    pub const ALL: [Kind; 13] = [
        Kind::LaserModeOff,
        Kind::LaserModeUnknown,
        Kind::SMaxDiffers,
        Kind::SMaxDiffersAllowed,
        Kind::SMaxUnknown,
        Kind::MinPower,
        Kind::Inches,
        Kind::BedSmaller,
        Kind::SpeedLower,
        Kind::SoftLimitsOff,
        Kind::SoftLimitsNoHoming,
        Kind::ArcCoarse,
        Kind::ArcFine,
    ];

    /// Whether a job must not be run with it.
    pub fn serious(self) -> bool {
        matches!(
            self,
            Kind::LaserModeOff | Kind::LaserModeUnknown | Kind::SMaxDiffers | Kind::SMaxUnknown
        )
    }

    /// The sentence in each language, in the order of [`Lang::ALL`]; `{0}` and `{1}` are the values.
    pub fn sentences(self) -> [&'static str; 8] {
        match self {
            Kind::LaserModeOff => [
                "The laser mode of the controller is off ($32={0}): the power does not follow the movement and the beam can stay on while the head stands.",
                "El modo láser del controlador está apagado ($32={0}): la potencia no sigue al movimiento y el haz puede quedar encendido con el cabezal parado.",
                "Der Lasermodus der Steuerung ist aus ($32={0}): die Leistung folgt der Bewegung nicht und der Strahl kann bei stehendem Kopf an bleiben.",
                "Le mode laser du contrôleur est désactivé ($32={0}) : la puissance ne suit pas le mouvement et le faisceau peut rester allumé tête arrêtée.",
                "La modalità laser del controllore è spenta ($32={0}): la potenza non segue il movimento e il raggio può restare acceso a testa ferma.",
                "コントローラのレーザーモードがオフです（$32={0}）：出力が移動に追従せず、ヘッドが止まったままビームが点灯し続けることがあります。",
                "控制器的激光模式已关闭（$32={0}）：功率不随运动变化，激光头停止时光束可能仍然开启。",
                "O modo laser do controlador está desligado ($32={0}): a potência não acompanha o movimento e o feixe pode ficar aceso com a cabeça parada.",
            ],
            Kind::LaserModeUnknown => [
                "The listing does not say whether the laser mode is on ($32): what is not known is taken as unsafe.",
                "El listado no dice si el modo láser está activado ($32): lo que no se sabe se considera inseguro.",
                "Die Liste sagt nicht, ob der Lasermodus an ist ($32): Unbekanntes gilt als unsicher.",
                "La liste ne dit pas si le mode laser est activé ($32) : ce qui est inconnu est tenu pour dangereux.",
                "L'elenco non dice se la modalità laser è attiva ($32): ciò che non si sa è considerato non sicuro.",
                "一覧にレーザーモード（$32）がありません：不明なものは安全でないとみなします。",
                "列表没有说明激光模式是否开启（$32）：未知情况按不安全处理。",
                "A listagem não diz se o modo laser está ligado ($32): o que não se sabe é considerado inseguro.",
            ],
            Kind::SMaxDiffers => [
                "Full power of the controller is S{0} ($30) but the program takes S{1} as full power: the power would not be the one asked.",
                "La potencia máxima del controlador es S{0} ($30) pero el programa toma S{1} como potencia máxima: la potencia no sería la pedida.",
                "Volle Leistung der Steuerung ist S{0} ($30), das Programm nimmt aber S{1} als volle Leistung: die Leistung wäre nicht die verlangte.",
                "La pleine puissance du contrôleur est S{0} ($30) mais le programme prend S{1} pour la pleine puissance : la puissance ne serait pas celle demandée.",
                "La piena potenza del controllore è S{0} ($30) ma il programma considera S{1} la piena potenza: la potenza non sarebbe quella richiesta.",
                "コントローラの最大出力は S{0}（$30）ですが、プログラムは S{1} を最大出力としています：指定した出力になりません。",
                "控制器的满功率为 S{0}（$30），而程序把 S{1} 当作满功率：实际功率将与要求不符。",
                "A potência máxima do controlador é S{0} ($30) mas o programa toma S{1} como potência máxima: a potência não seria a pedida.",
            ],
            Kind::SMaxDiffersAllowed => [
                "Full power is S{0} ($30), the program takes S{1}: only a warning by your settings, but a wrongly scaled power can burn more than asked.",
                "La potencia máxima es S{0} ($30), el programa toma S{1}: solo aviso por tus ajustes, pero una potencia mal escalada puede quemar de más.",
                "Volle Leistung ist S{0} ($30), das Programm nimmt S{1}: laut Einstellung nur Warnung, doch falsch skalierte Leistung kann stärker brennen.",
                "La pleine puissance est S{0} ($30), le programme prend S{1} : simple avertissement selon vos réglages, mais cela peut brûler plus.",
                "La piena potenza è S{0} ($30), il programma usa S{1}: solo un avviso per le tue impostazioni, ma una scala errata può bruciare di più.",
                "最大出力は S{0}（$30）、プログラムは S{1}：設定により警告のみですが、出力の換算が違うと焼きすぎることがあります。",
                "满功率为 S{0}（$30），程序按 S{1}：按您的设置仅作警告，但功率换算错误可能导致过度烧蚀。",
                "A potência máxima é S{0} ($30), o programa toma S{1}: só aviso pelas suas definições, mas uma escala errada pode queimar demais.",
            ],
            Kind::SMaxUnknown => [
                "The listing does not give the value of full power ($30): the program takes S{0}, and what is not known is taken as unsafe.",
                "El listado no da el valor de la potencia máxima ($30): el programa toma S{0}, y lo que no se sabe se considera inseguro.",
                "Die Liste nennt den Wert der vollen Leistung nicht ($30): das Programm nimmt S{0}, und Unbekanntes gilt als unsicher.",
                "La liste ne donne pas la valeur de la pleine puissance ($30) : le programme prend S{0}, et l'inconnu est tenu pour dangereux.",
                "L'elenco non dà il valore della piena potenza ($30): il programma usa S{0}, e ciò che non si sa è considerato non sicuro.",
                "一覧に最大出力の値（$30）がありません：プログラムは S{0} としていますが、不明なものは安全でないとみなします。",
                "列表没有给出满功率值（$30）：程序按 S{0} 处理，而未知情况按不安全处理。",
                "A listagem não indica o valor da potência máxima ($30): o programa toma S{0}, e o que não se sabe é considerado inseguro.",
            ],
            Kind::MinPower => [
                "The least value of S is {0} ($31): a power of zero in the program may not be zero.",
                "El valor mínimo de S es {0} ($31): una potencia cero del programa puede no ser cero.",
                "Der kleinste S-Wert ist {0} ($31): eine Leistung null im Programm ist vielleicht nicht null.",
                "La plus petite valeur de S est {0} ($31) : une puissance nulle du programme peut ne pas être nulle.",
                "Il valore minimo di S è {0} ($31): una potenza zero del programma potrebbe non essere zero.",
                "S の最小値は {0} です（$31）：プログラムの出力ゼロがゼロにならないことがあります。",
                "S 的最小值为 {0}（$31）：程序中的零功率可能并非零。",
                "O valor mínimo de S é {0} ($31): uma potência zero do programa pode não ser zero.",
            ],
            Kind::Inches => [
                "The controller reports in inches ($13=1): the positions it shows are not millimetres.",
                "El controlador informa en pulgadas ($13=1): las posiciones que muestra no son milímetros.",
                "Die Steuerung meldet in Zoll ($13=1): die gezeigten Positionen sind keine Millimeter.",
                "Le contrôleur rapporte en pouces ($13=1) : les positions affichées ne sont pas en millimètres.",
                "Il controllore riporta in pollici ($13=1): le posizioni mostrate non sono millimetri.",
                "コントローラはインチで報告します（$13=1）：表示される位置はミリメートルではありません。",
                "控制器以英寸报告（$13=1）：显示的位置不是毫米。",
                "O controlador informa em polegadas ($13=1): as posições mostradas não são milímetros.",
            ],
            Kind::BedSmaller => [
                "The travel of the controller, {0} mm, is smaller than the bed of the settings, {1} mm.",
                "El recorrido del controlador, {0} mm, es menor que la cama de los ajustes, {1} mm.",
                "Der Verfahrweg der Steuerung, {0} mm, ist kleiner als das Bett der Einstellungen, {1} mm.",
                "La course du contrôleur, {0} mm, est plus petite que le plateau des réglages, {1} mm.",
                "La corsa del controllore, {0} mm, è più piccola del piano delle impostazioni, {1} mm.",
                "コントローラの移動範囲 {0} mm は、設定のベッド {1} mm より小さいです。",
                "控制器的行程 {0} mm 小于设置中的工作台尺寸 {1} mm。",
                "O curso do controlador, {0} mm, é menor do que a mesa das definições, {1} mm.",
            ],
            Kind::SpeedLower => [
                "The fastest the controller moves is {0} mm/min and the program asks for {1} mm/min: it would move slower and put more energy into the material.",
                "Lo más rápido que mueve el controlador es {0} mm/min y el programa pide {1} mm/min: iría más despacio y metería más energía en el material.",
                "Die Steuerung fährt höchstens {0} mm/min, das Programm verlangt {1} mm/min: es führe langsamer und brächte mehr Energie ins Material.",
                "Le contrôleur va au plus à {0} mm/min et le programme demande {1} mm/min : il irait plus lentement et mettrait plus d'énergie dans la matière.",
                "Il controllore va al massimo a {0} mm/min e il programma chiede {1} mm/min: andrebbe più piano e metterebbe più energia nel materiale.",
                "コントローラの最高速度は {0} mm/分ですが、プログラムは {1} mm/分を要求しています：遅く動き、材料に入るエネルギーが増えます。",
                "控制器最快为 {0} mm/min，而程序要求 {1} mm/min：实际会更慢，进入材料的能量更多。",
                "O mais rápido que o controlador se move é {0} mm/min e o programa pede {1} mm/min: iria mais devagar e poria mais energia no material.",
            ],
            Kind::SoftLimitsOff => [
                "The soft limits are off ($20=0) although homing is on ($22=1): nothing stops the head at the end of the travel, so a move outside the bed is not refused by the controller.",
                "Los límites por software están apagados ($20=0) aunque el homing está activo ($22=1): nada detiene el cabezal al final del recorrido: el controlador no rechaza un movimiento fuera de la cama.",
                "Die Software-Grenzen sind aus ($20=0), obwohl die Referenzfahrt an ist ($22=1): nichts hält den Kopf am Ende des Verfahrwegs an, ein Verfahren über das Bett hinaus lehnt die Steuerung nicht ab.",
                "Les limites logicielles sont désactivées ($20=0) alors que le homing est actif ($22=1) : rien n'arrête la tête en fin de course, le contrôleur ne refuse donc pas un mouvement hors du plateau.",
                "I limiti software sono spenti ($20=0) anche se l'homing è attivo ($22=1): nulla ferma la testa a fine corsa, quindi il controllore non rifiuta un movimento fuori dal piano.",
                "ホーミングが有効（$22=1）なのにソフトリミットがオフです（$20=0）：移動範囲の端でヘッドを止めるものがなく、ベッド外への移動をコントローラは拒否しません。",
                "回零已开启（$22=1）但软限位已关闭（$20=0）：行程末端没有任何东西阻止激光头，控制器不会拒绝超出工作台的移动。",
                "Os limites por software estão desligados ($20=0) embora o homing esteja ativo ($22=1): nada pára a cabeça no fim do curso, por isso o controlador não recusa um movimento fora da mesa.",
            ],
            Kind::SoftLimitsNoHoming => [
                "The soft limits are on ($20=1) but homing is off ($22=0): they judge only the position of the power-up and can stop a good job or let a bad one pass.",
                "Los límites por software están activos ($20=1) pero el homing está apagado ($22=0): solo juzgan la posición del encendido y pueden parar un buen trabajo o dejar pasar uno malo.",
                "Die Software-Grenzen sind an ($20=1), die Referenzfahrt aus ($22=0): sie beurteilen nur die Einschaltposition und können einen guten Auftrag stoppen oder einen schlechten durchlassen.",
                "Limites logicielles activées ($20=1) mais homing désactivé ($22=0) : elles ne jugent que la position à la mise sous tension et peuvent bloquer un bon travail ou en laisser passer un mauvais.",
                "I limiti software sono attivi ($20=1) ma l'homing è spento ($22=0): giudicano solo la posizione all'accensione e possono fermare un lavoro giusto o lasciarne passare uno sbagliato.",
                "ソフトリミットは有効（$20=1）ですがホーミングはオフです（$22=0）：電源投入時の位置を基準に判断するため、正しいジョブを止めたり、誤ったジョブを通したりすることがあります。",
                "软限位已开启（$20=1）但回零已关闭（$22=0）：它们依据的只是开机时激光头所在的位置，可能误停正确的作业，也可能放过错误的作业。",
                "Os limites por software estão ligados ($20=1) mas o homing está desligado ($22=0): julgam só a posição do arranque e podem parar um bom trabalho ou deixar passar um mau.",
            ],
            Kind::ArcCoarse => [
                "The check reads arcs in pieces up to {0} mm from the true arc, much coarser than the {1} mm of $12 of the controller: the check is rougher than what the machine cuts.",
                "La comprobación lee los arcos en trozos a hasta {0} mm del arco real, mucho más gruesos que los {1} mm de $12 del controlador: es más burda que lo que corta la máquina.",
                "Die Prüfung liest Bögen in Stücken bis {0} mm vom echten Bogen, viel gröber als die {1} mm von $12 der Steuerung: sie ist ungenauer als das, was die Maschine schneidet.",
                "La vérification lit les arcs par morceaux jusqu'à {0} mm de l'arc réel, bien plus gros que les {1} mm de $12 du contrôleur : elle est plus grossière que ce que coupe la machine.",
                "Il controllo legge gli archi a pezzi fino a {0} mm dall'arco vero, molto più grossolani dei {1} mm di $12 del controllore: è più rozzo di ciò che la macchina taglia.",
                "チェックは円弧を、真の円弧から最大 {0} mm 離れた断片で読みます。コントローラの $12 の {1} mm よりずっと粗く、機械が切る形より大まかです。",
                "检查将圆弧读成与真实圆弧相距最多 {0} mm 的小段，比控制器 $12 的 {1} mm 粗得多：检查比机器实际切割的更粗略。",
                "A verificação lê os arcos em pedaços até {0} mm do arco verdadeiro, muito mais grossos do que os {1} mm de $12 do controlador: é mais tosca do que aquilo que a máquina corta.",
            ],
            Kind::ArcFine => [
                "The check reads arcs in pieces up to {0} mm from the true arc, much finer than the {1} mm of $12 of the controller: the machine may stray from the arc more than the check looked at.",
                "La comprobación lee los arcos en trozos a hasta {0} mm del arco real, mucho más finos que los {1} mm de $12 del controlador: la máquina puede desviarse del arco más de lo que miró la comprobación.",
                "Die Prüfung liest Bögen in Stücken bis {0} mm vom echten Bogen, viel feiner als die {1} mm von $12 der Steuerung: die Maschine kann stärker vom Bogen abweichen, als die Prüfung betrachtet hat.",
                "La vérification lit les arcs par morceaux jusqu'à {0} mm de l'arc réel, bien plus fins que les {1} mm de $12 du contrôleur : la machine peut s'écarter de l'arc plus que la vérification n'a regardé.",
                "Il controllo legge gli archi a pezzi fino a {0} mm dall'arco vero, molto più fini dei {1} mm di $12 del controllore: la macchina può scostarsi dall'arco più di quanto abbia guardato il controllo.",
                "チェックは円弧を、真の円弧から最大 {0} mm 離れた断片で読みます。コントローラの $12 の {1} mm よりずっと細かく、機械は確認した範囲より大きく円弧からずれることがあります。",
                "检查将圆弧读成与真实圆弧相距最多 {0} mm 的小段，比控制器 $12 的 {1} mm 细得多：机器偏离圆弧的程度可能超过检查所看的范围。",
                "A verificação lê os arcos em pedaços até {0} mm do arco verdadeiro, muito mais finos do que os {1} mm de $12 do controlador: a máquina pode afastar-se do arco mais do que aquilo que a verificação viu.",
            ],
        }
    }
}

/// One finding with the values of its sentence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub kind: Kind,
    pub values: Vec<String>,
}

impl Finding {
    pub fn text(&self, lang: Lang) -> String {
        let i = Lang::ALL.iter().position(|l| *l == lang).unwrap_or(0);
        let values: Vec<&str> = self.values.iter().map(String::as_str).collect();
        fill(self.kind.sentences()[i], &values)
    }
}

/// The findings as the settings judge them: with `s_max_mismatch_warns` a full power that differs from the one of the program is a warning instead of a serious finding. Nothing else changes,
/// and a full power that the listing does not give stays serious.
pub fn judge(mut found: Vec<Finding>, s_max_mismatch_warns: bool) -> Vec<Finding> {
    if s_max_mismatch_warns {
        for f in found.iter_mut().filter(|f| f.kind == Kind::SMaxDiffers) {
            f.kind = Kind::SMaxDiffersAllowed;
        }
    }
    found
}

/// Compares a listing with what a program assumes; the serious findings come first.
pub fn check(dump: &Dump, expect: &Expect) -> Vec<Finding> {
    let mut found: Vec<Finding> = Vec::new();
    let mut add = |kind: Kind, values: Vec<String>| found.push(Finding { kind, values });
    match dump.get(32) {
        Some(1.0) => {}
        Some(v) => add(Kind::LaserModeOff, vec![v.to_string()]),
        None => add(Kind::LaserModeUnknown, Vec::new()),
    }
    match dump.get(30) {
        Some(v) if (v - f64::from(expect.s_max)).abs() < 0.5 => {}
        Some(v) => add(
            Kind::SMaxDiffers,
            vec![v.to_string(), expect.s_max.to_string()],
        ),
        None => add(Kind::SMaxUnknown, vec![expect.s_max.to_string()]),
    }
    if let Some(v) = dump.get(31).filter(|v| *v > 0.0) {
        add(Kind::MinPower, vec![v.to_string()]);
    }
    if dump.get(13) == Some(1.0) {
        add(Kind::Inches, Vec::new());
    }
    match (dump.get(20), dump.get(22)) {
        (Some(soft), Some(homing)) if soft == 0.0 && homing != 0.0 => {
            add(Kind::SoftLimitsOff, Vec::new());
        }
        (Some(soft), Some(homing)) if soft != 0.0 && homing == 0.0 => {
            add(Kind::SoftLimitsNoHoming, Vec::new());
        }
        _ => {}
    }
    // the controller cuts an arc in pieces that lie `$12` from it; a check that reads them much coarser sees a rougher arc than the machine cuts, and one that reads them much finer looks at a
    // closer arc than the machine cuts (the factor is the same both ways). A `$12` that is not listed is not guessed
    if let (Some(tolerance), Some(own)) =
        (expect.arc_tolerance_mm, dump.get(12).filter(|v| *v > 0.0))
    {
        let kind = match arc_side(tolerance, own) {
            ArcSide::Coarse => Some(Kind::ArcCoarse),
            ArcSide::Fine => Some(Kind::ArcFine),
            ArcSide::Close => None,
        };
        if let Some(kind) = kind {
            add(kind, vec![tolerance.to_string(), own.to_string()]);
        }
    }
    if let Some((bx, by)) = expect.bed_mm {
        for (number, bed) in [(130, bx), (131, by)] {
            if let Some(travel) = dump.get(number).filter(|t| *t + 1e-6 < bed) {
                add(Kind::BedSmaller, vec![travel.to_string(), bed.to_string()]);
            }
        }
    }
    if let Some(feed) = expect.max_feed_mm_min {
        let slowest = [dump.get(110), dump.get(111)]
            .into_iter()
            .flatten()
            .fold(f64::INFINITY, f64::min);
        if feed > slowest + 1e-6 {
            add(
                Kind::SpeedLower,
                vec![slowest.to_string(), feed.to_string()],
            );
        }
    }
    found
}
