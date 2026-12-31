// =============================================================================
// EH3D-PHOENIX-LASER - src/testcli.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
// EH3D-PHOENIX-LASER - the commands interval, kerf, controller, explain, record and merge.
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D). GPL-3.0-or-later.
//! Two test programs (the spacing of the lines and the width of the beam), the comparison of a saved listing of the settings of the controller, the meaning of its alarms, and the results of the
//! tests and other libraries put into a library of materials (`record`, `merge`). A test program is written only when it passes the check of the machine of the settings. Nothing here talks to a
//! machine.

use crate::cli_args::{finish, flag, num, switch};
use crate::{take_profile, whole};
use eh3d_phoenix_laser::calibrate::{
    interval_test, kerf_from_gap, kerf_test, scan_offset_test, series, Grid, Kerf,
};
use eh3d_phoenix_laser::gcode_out::{header, sha256_hex, Header};
use eh3d_phoenix_laser::grblcodes;
use eh3d_phoenix_laser::grblset;
use eh3d_phoenix_laser::journal;
use eh3d_phoenix_laser::lang::Lang;
use eh3d_phoenix_laser::libedit::{self, Measured, OnClash};
use eh3d_phoenix_laser::pathlist;
use eh3d_phoenix_laser::safety;
use eh3d_phoenix_laser::vconfig::{self, Settings};
use eh3d_phoenix_laser::verify;
use eh3d_phoenix_laser::window::{same_file, write_atomic};
use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// The settings of `--config`, with the machine of `--profile` and the limits of the command line over them.
fn machine(args: &mut Vec<String>) -> Result<(Settings, Option<String>), String> {
    let config = flag(args, "--config")?;
    let mut s = match &config {
        Some(path) => vconfig::load(Path::new(path))?,
        None => Settings::default(),
    };
    take_profile(args, &mut s, config.is_some())?;
    if let Some(v) = flag(args, "--smax")? {
        s.machine.s_max = whole(&v, "--smax")?;
    }
    if let Some(v) = flag(args, "--max-power")? {
        s.machine.max_power_percent = num(&v, "--max-power")?;
    }
    if let Some(v) = flag(args, "--max-speed")? {
        s.machine.max_speed_mm_min = num(&v, "--max-speed")?;
    }
    if let Some(v) = flag(args, "--bed")? {
        let (x, y) = v.split_once(',').ok_or("--bed needs X,Y")?;
        s.machine.bed_mm = Some((num(x, "--bed")?, num(y, "--bed")?));
    }
    Ok((s, config))
}

fn limits(s: &Settings) -> verify::Limits {
    let m = s.machine;
    verify::Limits {
        s_max: m.s_max,
        max_power_percent: m.max_power_percent,
        max_speed_mm_min: m.max_speed_mm_min,
        bed_mm: m.bed_mm,
        accel_mm_s2: 1000.0,
        rapid_mm_min: m.rapid_mm_min,
        overscan_mm: s.verify.overscan_mm,
        arc_tolerance_mm: s.verify.arc_tolerance_mm,
    }
}

/// Writes a test program after the check of the machine, never over the settings.
fn write_checked(
    out: &str,
    config: &Option<String>,
    s: &Settings,
    program: &str,
    tools: &str,
) -> Result<(), String> {
    if config
        .as_deref()
        .is_some_and(|c| same_file(Path::new(c), Path::new(out)))
    {
        return Err(format!(
            "{out}: the output would be written over the settings it is made from"
        ));
    }
    let head = header(&Header {
        generator: "phoenix-laser",
        version: env!("CARGO_PKG_VERSION"),
        source: None,
        tools,
    });
    let text = format!("{head}{program}");
    let v = verify::verify_with(text.as_bytes(), &limits(s), &verify::guard_of(s))?;
    if !v.passes() {
        return Err(format!(
            "the test program was not written: {}",
            v.problems.join("; ")
        ));
    }
    crate::outfile::write_text(Path::new(out), &text)?;
    if let Err(e) = journal::auto_note(&s.journal, out, text.as_bytes(), "auto: written") {
        eprintln!("note: the journal was not noted: {e}");
    }
    Ok(())
}

/// The power of a test, held by the limit of power of the machine.
fn required(args: &mut Vec<String>, name: &str) -> Result<f64, String> {
    num(
        &flag(args, name)?.ok_or_else(|| format!("{name} is needed"))?,
        name,
    )
}

pub fn interval_job(mut args: Vec<String>) -> Result<(), String> {
    let (s, config) = machine(&mut args)?;
    let spacings = series(
        &flag(&mut args, "--spacings")?.ok_or("--spacings is needed")?,
        "--spacings",
    )?;
    let power = required(&mut args, "--power")?;
    let feed = required(&mut args, "--feed")?;
    let mut g = Grid {
        s_max: s.machine.s_max,
        ..Grid::default()
    };
    if let Some(v) = flag(&mut args, "--square-mm")? {
        g.square_mm = num(&v, "--square-mm")?;
    }
    if let Some(v) = flag(&mut args, "--gap-mm")? {
        g.gap_mm = num(&v, "--gap-mm")?;
    }
    let label = flag(&mut args, "--label-mm")?
        .map(|v| num(&v, "--label-mm"))
        .transpose()?;
    let no_labels = switch(&mut args, "--no-labels");
    if no_labels && label.is_some() {
        return Err("--label-mm and --no-labels cannot be given together".into());
    }
    let label = (!no_labels).then_some(label.unwrap_or(2.0));
    finish(&args, 1)?;
    let out = args.first().ok_or("interval needs an output file")?;
    let program = interval_test(&spacings, power, feed, &g, label)?;
    let program = s
        .machine
        .laser_mode
        .apply(&program, s.machine.overscan_mm)?
        .gcode;
    write_checked(
        out,
        &config,
        &s,
        &program,
        &format!("laser, S 0-{}, test of the spacing of the lines", g.s_max),
    )?;
    println!("{} squares written to {out}", spacings.len());
    Ok(())
}

pub fn scan_test_job(mut args: Vec<String>) -> Result<(), String> {
    let (s, config) = machine(&mut args)?;
    let offsets = series(
        &flag(&mut args, "--offsets")?.ok_or("--offsets is needed")?,
        "--offsets",
    )?;
    let power = required(&mut args, "--power")?;
    let feed = required(&mut args, "--feed")?;
    safety::check_power("--power", power, s.machine.max_power_percent)?;
    safety::check_speed("--feed", feed, s.machine.max_speed_mm_min)?;
    let mut g = Grid {
        s_max: s.machine.s_max,
        ..Grid::default()
    };
    if let Some(v) = flag(&mut args, "--square-mm")? {
        g.square_mm = num(&v, "--square-mm")?;
    }
    if let Some(v) = flag(&mut args, "--gap-mm")? {
        g.gap_mm = num(&v, "--gap-mm")?;
    }
    let line = flag(&mut args, "--line-mm")?
        .map(|v| num(&v, "--line-mm"))
        .transpose()?
        .unwrap_or(0.2);
    let label = flag(&mut args, "--label-mm")?
        .map(|v| num(&v, "--label-mm"))
        .transpose()?;
    let no_labels = switch(&mut args, "--no-labels");
    if no_labels && label.is_some() {
        return Err("--label-mm and --no-labels cannot be given together".into());
    }
    let label = (!no_labels).then_some(label.unwrap_or(2.0));
    finish(&args, 1)?;
    let out = args.first().ok_or("scantest needs an output file")?;
    let program = scan_offset_test(
        &offsets,
        line,
        power,
        feed,
        s.machine.overscan_mm,
        &g,
        label,
    )?;
    let program = s
        .machine
        .laser_mode
        .apply(&program, s.machine.overscan_mm)?
        .gcode;
    write_checked(
        out,
        &config,
        &s,
        &program,
        &format!(
            "laser, S 0-{}, test of the offset of the returning lines",
            g.s_max
        ),
    )?;
    println!("{} squares written to {out}", offsets.len());
    Ok(())
}

pub fn kerf_job(mut args: Vec<String>) -> Result<(), String> {
    let strips = flag(&mut args, "--strips")?
        .map(|v| whole(&v, "--strips"))
        .transpose()?
        .unwrap_or(10);
    if let Some(v) = flag(&mut args, "--gap")? {
        let gap = num(&v, "--gap")?;
        finish(&args, 0)?;
        println!(
            "width of the beam: {:.3} mm (a gap of {gap} mm over {} cuts)",
            kerf_from_gap(gap, strips)?,
            strips + 1
        );
        return Ok(());
    }
    let (s, config) = machine(&mut args)?;
    let mut k = Kerf {
        strips,
        ..Kerf::default()
    };
    k.power_percent = required(&mut args, "--power")?;
    k.feed_mm_min = required(&mut args, "--feed")?;
    if let Some(v) = flag(&mut args, "--strip-mm")? {
        k.strip_mm = num(&v, "--strip-mm")?;
    }
    if let Some(v) = flag(&mut args, "--height-mm")? {
        k.height_mm = num(&v, "--height-mm")?;
    }
    if let Some(v) = flag(&mut args, "--passes")? {
        k.passes = whole(&v, "--passes")?;
    }
    finish(&args, 1)?;
    let out = args.first().ok_or("kerf needs an output file")?;
    let program = kerf_test(&k, s.machine.s_max)?;
    let program = s
        .machine
        .laser_mode
        .apply(&program, s.machine.overscan_mm)?
        .gcode;
    write_checked(
        out,
        &config,
        &s,
        &program,
        &format!(
            "laser, S 0-{}, test of the width of the beam",
            s.machine.s_max
        ),
    )?;
    println!(
        "{} strips written to {out}; push them to one side, measure the gap and run: phoenix-laser kerf --gap MM --strips {}",
        k.strips, k.strips
    );
    Ok(())
}

fn language(args: &mut Vec<String>) -> Result<Lang, String> {
    match flag(args, "--lang")? {
        Some(code) => Lang::from_code(&code).ok_or_else(|| {
            format!("--lang '{code}' is not one of en, es, de, fr, it, ja, zh or pt")
        }),
        None => Ok(Lang::from_env()),
    }
}

/// Reads a saved listing of the settings of the controller.
pub fn read_dump(path: &str) -> Result<grblset::Dump, String> {
    let meta = fs::metadata(path).map_err(|e| format!("{path}: {e}"))?;
    if meta.len() > grblset::MAX_DUMP_BYTES as u64 {
        return Err(format!(
            "{path}: the listing of the settings is larger than {} bytes",
            grblset::MAX_DUMP_BYTES
        ));
    }
    let bytes = pathlist::read_file(path).map_err(|e| format!("{path}: {e}"))?;
    let text =
        eh3d_phoenix_laser::vector::decode_text(&bytes).map_err(|e| format!("{path}: {e}"))?;
    grblset::parse(text).map_err(|e| format!("{path}: {e}"))
}

pub fn controller_job(mut args: Vec<String>) -> Result<(), String> {
    let lang = language(&mut args)?;
    let (s, _) = machine(&mut args)?;
    let older = flag(&mut args, "--compare")?;
    finish(&args, 1)?;
    let path = args
        .first()
        .ok_or("controller needs the saved answer of the controller to $$")?;
    let dump = read_dump(path)?;
    if let Some(older) = older {
        let before = read_dump(&older)?;
        for line in grblset::changes_text(&grblset::changes(&before, &dump), lang) {
            println!("{line}");
        }
    }
    let found = grblset::judge(
        grblset::check(
            &dump,
            &grblset::Expect {
                s_max: s.machine.s_max,
                bed_mm: s.machine.bed_mm,
                max_feed_mm_min: None,
                arc_tolerance_mm: None,
            },
        ),
        s.verify.s_max_mismatch_warns,
    );
    for f in &found {
        let mark = if f.kind.serious() { "!!" } else { "--" };
        println!("{mark} {}", f.text(lang));
    }
    let serious = found.iter().filter(|f| f.kind.serious()).count();
    println!("{} setting(s) read, {} finding(s)", dump.len(), found.len());
    if serious == 0 {
        Ok(())
    } else {
        Err(format!("{path}: {serious} serious finding(s)"))
    }
}

/// The first line of the list of the first run, in the order of [`Lang::ALL`].
const FIRST_RUN_HEAD: [&str; 8] = [
    "First run at a laser: a person does each step and ticks it off; the program checks none of this.",
    "Primera puesta en marcha de un láser: una persona hace cada paso y lo marca; el programa no comprueba nada de esto.",
    "Erste Inbetriebnahme eines Lasers: eine Person führt jeden Schritt aus und hakt ihn ab; das Programm prüft nichts davon.",
    "Première mise en route d'un laser : une personne fait chaque étape et la coche ; le programme n'en vérifie aucune.",
    "Prima messa in funzione di un laser: una persona esegue ogni passo e lo spunta; il programma non ne controlla nessuno.",
    "レーザーの初回運転：各手順は人が実施して確認します。このプログラムはいずれも検査しません。",
    "激光首次运行：每一步由人完成并逐项确认；本程序不会检查其中任何一项。",
    "Primeira colocação de um laser em funcionamento: uma pessoa faz cada passo e assinala-o; o programa não verifica nenhum.",
];

/// The last line of the list of the first run.
const FIRST_RUN_NOTE: [&str; 8] = [
    "This list turns nothing on or off. Nothing of this program has been run on a real laser yet.",
    "Esta lista no activa ni desactiva nada. Todavía nada de este programa se ha probado en un láser real.",
    "Diese Liste schaltet nichts ein oder aus. Nichts an diesem Programm wurde bisher an einem echten Laser erprobt.",
    "Cette liste n'active ni ne désactive rien. Rien de ce programme n'a encore été essayé sur un vrai laser.",
    "Questo elenco non attiva né disattiva nulla. Niente di questo programma è ancora stato provato su un laser reale.",
    "この一覧は何も有効化・無効化しません。このプログラムはまだ実際のレーザーで試されていません。",
    "此清单不会开启或关闭任何功能。本程序尚未在真实激光器上运行过。",
    "Esta lista não liga nem desliga nada. Nada deste programa foi ainda experimentado num laser real.",
];

/// The steps of the first run at a real laser, each in the order of [`Lang::ALL`]. They are read by a person: no part of the program asks for them or knows whether they were done.
const FIRST_RUN: [[&str; 8]; 10] = [
    [
        "Clear the bed and its surroundings of anything that burns, keep a fire extinguisher within reach and switch on the extraction or open a window.",
        "Despejar la cama y su entorno de todo lo que arda, tener un extintor al alcance y encender la extracción o abrir una ventana.",
        "Bett und Umgebung von allem Brennbaren freiräumen, einen Feuerlöscher griffbereit halten und die Absaugung einschalten oder ein Fenster öffnen.",
        "Dégager le plateau et ses abords de tout ce qui brûle, garder un extincteur à portée et mettre l'extraction en marche ou ouvrir une fenêtre.",
        "Liberare il piano e i dintorni da tutto ciò che brucia, tenere a portata un estintore e accendere l'aspirazione o aprire una finestra.",
        "ベッドとその周囲から燃えるものを取り除き、消火器を手の届く所に置き、排気装置を入れるか窓を開けます。",
        "清除工作台及周围的可燃物，把灭火器放在伸手可及之处，并开启排风或打开窗户。",
        "Libertar a mesa e os arredores de tudo o que arde, ter um extintor ao alcance e ligar a extração ou abrir uma janela.",
    ],
    [
        "Wear goggles made for the wavelength of this laser, and let nobody in the room without them while it burns.",
        "Ponerse gafas hechas para la longitud de onda de este láser y no dejar entrar a nadie sin ellas mientras quema.",
        "Eine für die Wellenlänge dieses Lasers gebaute Schutzbrille tragen und niemanden ohne Brille im Raum lassen, solange er brennt.",
        "Porter des lunettes prévues pour la longueur d'onde de ce laser et ne laisser entrer personne sans elles pendant qu'il grave.",
        "Indossare occhiali adatti alla lunghezza d'onda di questo laser e non lasciare entrare nessuno senza mentre brucia.",
        "このレーザーの波長に合った保護メガネをかけ、加工中はメガネのない人を部屋に入れません。",
        "佩戴适合本激光波长的护目镜，加工期间不要让没有护目镜的人进入房间。",
        "Usar óculos feitos para o comprimento de onda deste laser e não deixar entrar ninguém sem eles enquanto grava.",
    ],
    [
        "Find the emergency stop and press it once with the head still: the laser must go off and the head must stop; do not go on if it does not.",
        "Localizar la parada de emergencia y pulsarla una vez con el cabezal quieto: el láser debe apagarse y el cabezal pararse; si no ocurre, no continuar.",
        "Den Not-Aus finden und einmal bei stehendem Kopf drücken: der Laser muss ausgehen und der Kopf anhalten; wenn nicht, nicht weitermachen.",
        "Repérer l'arrêt d'urgence et l'actionner une fois tête immobile : le laser doit s'éteindre et la tête s'arrêter ; sinon, ne pas continuer.",
        "Trovare l'arresto di emergenza e premerlo una volta a testa ferma: il laser deve spegnersi e la testa fermarsi; altrimenti non proseguire.",
        "非常停止ボタンの位置を確かめ、ヘッドが止まっている状態で一度押します：レーザーが消えヘッドが止まらなければ先へ進みません。",
        "找到急停按钮，在激光头静止时按一次：激光必须熄灭、激光头必须停下；否则不要继续。",
        "Localizar a paragem de emergência e carregar nela uma vez com a cabeça parada: o laser tem de se apagar e a cabeça parar; se não, não continuar.",
    ],
    [
        "Open each interlock one at a time (door, lid, key): the laser must not turn on while any of them is open.",
        "Abrir cada enclavamiento por separado (puerta, tapa, llave): el láser no debe encenderse mientras alguno esté abierto.",
        "Jede Verriegelung einzeln öffnen (Tür, Deckel, Schlüssel): der Laser darf nicht angehen, solange eine offen ist.",
        "Ouvrir chaque verrouillage un par un (porte, capot, clé) : le laser ne doit pas s'allumer tant qu'un seul est ouvert.",
        "Aprire ogni interblocco uno alla volta (porta, coperchio, chiave): il laser non deve accendersi finché uno è aperto.",
        "インターロック（扉・カバー・キー）を一つずつ開けます：どれか一つでも開いている間はレーザーが点灯してはいけません。",
        "逐个打开联锁装置（门、盖、钥匙）：只要有一个打开，激光就不能开启。",
        "Abrir cada bloqueio de segurança um de cada vez (porta, tampa, chave): o laser não pode acender enquanto algum estiver aberto.",
    ],
    [
        "Try each forbidden zone of the settings: a program that crosses it must be refused, and measure with the laser off that the zone covers the clamp or the fixture at the machine.",
        "Probar cada zona prohibida de los ajustes: un programa que la cruce debe rechazarse, y medir con el láser apagado que la zona cubre de verdad la mordaza o el utillaje.",
        "Jede Sperrzone der Einstellungen erproben: ein Programm, das sie kreuzt, muss abgelehnt werden; bei ausgeschaltetem Laser nachmessen, dass sie die Spannvorrichtung abdeckt.",
        "Essayer chaque zone interdite des réglages : un programme qui la traverse doit être refusé, et mesurer laser éteint que la zone couvre bien le bridage à la machine.",
        "Provare ogni zona vietata delle impostazioni: un programma che la attraversa va rifiutato, e misurare a laser spento che la zona copra davvero il morsetto sulla macchina.",
        "設定の禁止領域を一つずつ試します：横切るプログラムは拒否されなければならず、レーザーを消した状態で領域が実機のクランプを覆うことを測って確かめます。",
        "逐个试验设置中的禁区：穿过禁区的程序必须被拒绝，并在激光关闭时实测确认禁区确实覆盖机器上的夹具。",
        "Experimentar cada zona proibida das definições: um programa que a atravesse tem de ser recusado, e medir com o laser desligado que a zona cobre mesmo o grampo na máquina.",
    ],
    [
        "Save the answer of the controller to $$ and run `phoenix-laser controller` on it: `$32` must be 1 (laser mode) and `$30` the full power of the program.",
        "Guardar la respuesta del controlador a $$ y pasarle `phoenix-laser controller`: `$32` debe ser 1 (modo láser) y `$30` la potencia máxima del programa.",
        "Die Antwort der Steuerung auf $$ speichern und `phoenix-laser controller` darauf anwenden: `$32` muss 1 sein (Lasermodus), `$30` die volle Leistung des Programms.",
        "Enregistrer la réponse du contrôleur à $$ et lui appliquer `phoenix-laser controller` : `$32` doit valoir 1 (mode laser) et `$30` la pleine puissance du programme.",
        "Salvare la risposta del controllore a $$ e darla a `phoenix-laser controller`: `$32` deve essere 1 (modalità laser) e `$30` la piena potenza del programma.",
        "`$$` へのコントローラの応答を保存し `phoenix-laser controller` で調べます：`$32` は 1（レーザーモード）、`$30` はプログラムの最大出力と一致している必要があります。",
        "保存控制器对 `$$` 的应答并用 `phoenix-laser controller` 检查：`$32` 必须为 1（激光模式），`$30` 必须等于程序的满功率。",
        "Guardar a resposta do controlador a $$ e passá-la a `phoenix-laser controller`: `$32` tem de ser 1 (modo laser) e `$30` a potência máxima do programa.",
    ],
    [
        "Check the program with `phoenix-laser verify` and read every note: a program that fails is not run, and a note is not for skipping.",
        "Comprobar el programa con `phoenix-laser verify` y leer cada nota: un programa que falla no se ejecuta y una nota no se salta.",
        "Das Programm mit `phoenix-laser verify` prüfen und jede Notiz lesen: ein durchgefallenes Programm wird nicht gefahren, eine Notiz nicht übergangen.",
        "Vérifier le programme avec `phoenix-laser verify` et lire chaque note : un programme en échec n'est pas lancé et une note ne se saute pas.",
        "Controllare il programma con `phoenix-laser verify` e leggere ogni nota: un programma che fallisce non si esegue e una nota non si salta.",
        "`phoenix-laser verify` でプログラムを検査し、すべての注記を読みます：不合格のプログラムは実行せず、注記も読み飛ばしません。",
        "用 `phoenix-laser verify` 检查程序并阅读每条提示：未通过的程序不要运行，提示也不能跳过。",
        "Verificar o programa com `phoenix-laser verify` e ler cada nota: um programa que falha não se executa e uma nota não se salta.",
    ],
    [
        "Frame the job with the laser off (`phoenix-laser frame`) and see that the head stays over the material and inside the bed.",
        "Enmarcar el trabajo con el láser apagado (`phoenix-laser frame`) y ver que el cabezal queda sobre el material y dentro de la cama.",
        "Den Auftrag bei ausgeschaltetem Laser abfahren (`phoenix-laser frame`) und prüfen, dass der Kopf über dem Material und im Bett bleibt.",
        "Encadrer le travail laser éteint (`phoenix-laser frame`) et vérifier que la tête reste sur la matière et dans le plateau.",
        "Inquadrare il lavoro a laser spento (`phoenix-laser frame`) e vedere che la testa resti sul materiale e dentro il piano.",
        "レーザーを消したまま `phoenix-laser frame` で枠をなぞり、ヘッドが材料の上とベッドの内側にとどまることを確かめます。",
        "关闭激光，用 `phoenix-laser frame` 走一遍外框，确认激光头始终在材料上方且在工作台内。",
        "Percorrer o contorno do trabalho com o laser desligado (`phoenix-laser frame`) e ver que a cabeça fica sobre o material e dentro da mesa.",
    ],
    [
        "Make the first burn at the lowest power on a scrap of the same material, with a person watching it all the time and a hand near the stop.",
        "Hacer la primera quema con la potencia más baja sobre un retal del mismo material, con alguien mirando todo el tiempo y una mano cerca de la parada.",
        "Den ersten Brand mit kleinster Leistung auf einem Rest desselben Materials machen, ständig beobachtet und mit einer Hand nahe dem Not-Aus.",
        "Faire la première gravure à la puissance la plus basse sur une chute du même matériau, sous surveillance constante et une main près de l'arrêt.",
        "Fare la prima bruciatura alla potenza più bassa su uno scarto dello stesso materiale, sempre sorvegliata e con una mano vicino all'arresto.",
        "最初の加工は同じ材料の端材で最小の出力で行い、常に誰かが見守り、手を停止ボタンの近くに置きます。",
        "第一次加工用同种材料的边角料、以最低功率进行，全程有人看守，手放在急停按钮附近。",
        "Fazer a primeira queima com a potência mais baixa num resto do mesmo material, sempre vigiada e com uma mão perto da paragem.",
    ],
    [
        "Write down what worked: `phoenix-laser record` puts the power and the speed of a good test into the library of materials, marked as not verified.",
        "Anotar lo que funcionó: `phoenix-laser record` pone la potencia y la velocidad de una buena prueba en la biblioteca de materiales, sin verificar.",
        "Festhalten, was funktioniert hat: `phoenix-laser record` trägt Leistung und Geschwindigkeit eines guten Tests als nicht geprüft in die Materialbibliothek ein.",
        "Noter ce qui a fonctionné : `phoenix-laser record` place la puissance et la vitesse d'un bon essai dans la bibliothèque de matériaux, non vérifiées.",
        "Annotare ciò che ha funzionato: `phoenix-laser record` mette potenza e velocità di una buona prova nella libreria dei materiali, non verificate.",
        "うまくいった値を記録します：`phoenix-laser record` は良好なテストの出力と速度を、未検証としてライブラリに書き込みます。",
        "记下行得通的参数：`phoenix-laser record` 会把一次良好测试的功率和速度以“未验证”写入材料库。",
        "Anotar o que funcionou: `phoenix-laser record` põe a potência e a velocidade de um bom teste na biblioteca de materiais, por verificar.",
    ],
];

/// `checklist`: the steps of the first run at a real laser, in a language. It writes a list to be read by a person and checks nothing.
pub fn checklist_job(mut args: Vec<String>) -> Result<(), String> {
    let lang = language(&mut args)?;
    let signed = flag(&mut args, "--sign")?;
    let log = flag(&mut args, "--journal")?;
    finish(&args, 0)?;
    let i = Lang::ALL.iter().position(|l| *l == lang).unwrap_or(0);
    let mut list = format!("{}\n", FIRST_RUN_HEAD[i]);
    for (n, step) in FIRST_RUN.iter().enumerate() {
        list.push_str(&format!("{}. {}\n", n + 1, step[i]));
    }
    list.push_str(&format!("{}\n", FIRST_RUN_NOTE[i]));
    match (signed, log) {
        (None, None) => {
            print!("{list}");
            Ok(())
        }
        (Some(who), Some(log)) => sign_first_run(&list, &who, &log, i),
        _ => Err("--sign NAME and --journal LOG go together".into()),
    }
}

/// What `checklist --sign` says, in the order of [`Lang::ALL`]; `{0}` is the journal.
const FIRST_RUN_SIGNED: [&str; 8] = [
    "signature noted in {0}. The program checked no step. To require the first run, write first_run = done and require_first_run = on in [interlocks].",
    "firma anotada en {0}. El programa no ha comprobado ningún paso. Para exigir la primera puesta en marcha, escriba first_run = done y require_first_run = on en [interlocks].",
    "Unterschrift in {0} vermerkt. Das Programm hat keinen Schritt geprüft. Um die Erstinbetriebnahme zu verlangen, first_run = done und require_first_run = on in [interlocks] eintragen.",
    "signature notée dans {0}. Le programme n'a vérifié aucune étape. Pour exiger la première mise en route, écrire first_run = done et require_first_run = on dans [interlocks].",
    "firma annotata in {0}. Il programma non ha controllato alcun passo. Per esigere la prima messa in funzione, scrivere first_run = done e require_first_run = on in [interlocks].",
    "{0} に署名を記録しました。プログラムはどの手順も検査していません。初回運転を必須にするには [interlocks] に first_run = done と require_first_run = on を書いてください。",
    "签名已记入 {0}。程序没有检查任何步骤。若要求必须完成首次运行，请在 [interlocks] 中写入 first_run = done 和 require_first_run = on。",
    "assinatura anotada em {0}. O programa não verificou nenhum passo. Para exigir a primeira colocação em funcionamento, escreva first_run = done e require_first_run = on em [interlocks].",
];

/// The list of the first run, signed by a person, as a line of the journal: the hash is the one of the list in the language it was read in.
fn sign_first_run(list: &str, who: &str, log: &str, lang_at: usize) -> Result<(), String> {
    let who = journal::field("--sign", who)?;
    if who.is_empty() {
        return Err("--sign needs the name of the person".into());
    }
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| "the clock of the computer is before 1970".to_string())?
        .as_secs();
    let entry = journal::Entry {
        time: journal::utc(seconds),
        sha256: sha256_hex(list.as_bytes()),
        passed: true,
        program: "first-run-list".to_string(),
        material: String::new(),
        who,
        note: "signed by a person; the program checked no step".to_string(),
    };
    let before = journal_text(log)?;
    let text = journal::append(&before, &entry).map_err(|e| format!("{log}: {e}"))?;
    write_atomic(Path::new(log), &text)?;
    print!("{list}");
    println!("{}", FIRST_RUN_SIGNED[lang_at].replace("{0}", log));
    Ok(())
}

pub fn explain_job(mut args: Vec<String>) -> Result<(), String> {
    let lang = language(&mut args)?;
    finish(&args, 2)?;
    if args.is_empty() {
        return Err("explain needs ALARM:n or error:n".into());
    }
    println!("{}", grblcodes::explain(&args.join(" "), lang)?);
    Ok(())
}

/// `record`: the result of a test written into a material, held by the limits of the machine of the settings.
/// The journal as it is; a file that is not there yet is an empty one.
fn journal_text(path: &str) -> Result<String, String> {
    match fs::metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(String::new()),
        Err(e) => return Err(format!("{path}: {e}")),
        Ok(meta) if meta.len() > journal::MAX_BYTES as u64 => {
            return Err(format!(
                "{path}: the journal is larger than {} bytes",
                journal::MAX_BYTES
            ))
        }
        Ok(_) => {}
    }
    pathlist::read_text(path).map_err(|e| format!("{path}: {e}"))
}

/// The program a command of the journal names, checked against the machine of the settings.
fn journal_check(path: &str, s: &Settings) -> Result<verify::Verdict, String> {
    let meta = fs::metadata(path).map_err(|e| format!("{path}: {e}"))?;
    if meta.len() > s.read.limits.max_file_bytes as u64 {
        return Err(format!(
            "{path}: the file is larger than {} bytes (max_file_bytes)",
            s.read.limits.max_file_bytes
        ));
    }
    let bytes = pathlist::read_file(path).map_err(|e| format!("{path}: {e}"))?;
    verify::verify_with(&bytes, &limits(s), &verify::guard_of(s))
        .map_err(|e| format!("{path}: {e}"))
}

fn entry_line(e: &journal::Entry, lang: Lang) -> String {
    let verdict = if e.passed {
        journal::Word::Passed
    } else {
        journal::Word::Failed
    };
    let mut out = format!(
        "{}  {}  {}  {}",
        e.time,
        &e.sha256[..12],
        e.program,
        verdict.text(lang)
    );
    for extra in [&e.material, &e.who, &e.note] {
        if !extra.is_empty() {
            out.push_str("  | ");
            out.push_str(extra);
        }
    }
    out
}

/// `journal add|list|check`: the record of what a person says was burnt.
pub fn journal_job(mut args: Vec<String>) -> Result<(), String> {
    let usage = "journal needs add LOG PROGRAM.nc, list LOG or check LOG PROGRAM.nc";
    if args.is_empty() {
        return Err(usage.into());
    }
    let what = args.remove(0);
    let lang = language(&mut args)?;
    match what.as_str() {
        "list" => {
            finish(&args, 1)?;
            let log = args.first().ok_or(usage)?;
            fs::metadata(log).map_err(|e| format!("{log}: {e}"))?;
            let entries = journal::parse(&journal_text(log)?).map_err(|e| format!("{log}: {e}"))?;
            if entries.is_empty() {
                println!("{}", journal::Word::Empty.text(lang));
                return Ok(());
            }
            for e in &entries {
                println!("{}", entry_line(e, lang));
            }
            println!("{}", journal::Word::Reminder.text(lang));
            Ok(())
        }
        "check" => {
            finish(&args, 2)?;
            let [log, program] = args.as_slice() else {
                return Err(usage.into());
            };
            fs::metadata(log).map_err(|e| format!("{log}: {e}"))?;
            let entries = journal::parse(&journal_text(log)?).map_err(|e| format!("{log}: {e}"))?;
            let meta = fs::metadata(program).map_err(|e| format!("{program}: {e}"))?;
            if meta.len() > Settings::default().read.limits.max_file_bytes as u64 {
                return Err(format!("{program}: the file is too large"));
            }
            let bytes = pathlist::read_file(program).map_err(|e| format!("{program}: {e}"))?;
            let hash = sha256_hex(&bytes);
            let found: Vec<_> = entries.iter().filter(|e| e.sha256 == hash).collect();
            if found.is_empty() {
                return Err(format!("{program}: {}", journal::Word::Missing.text(lang)));
            }
            println!("{}:", journal::Word::Found.text(lang));
            for e in &found {
                println!("{}", entry_line(e, lang));
            }
            println!("{}", journal::Word::Reminder.text(lang));
            if found.iter().all(|e| !e.passed) {
                return Err(format!(
                    "{program}: {}",
                    journal::Word::OnlyFailed.text(lang)
                ));
            }
            Ok(())
        }
        "add" => {
            let material = flag(&mut args, "--material")?.unwrap_or_default();
            let who = flag(&mut args, "--who")?.unwrap_or_default();
            let note = flag(&mut args, "--note")?.unwrap_or_default();
            let (s, config) = machine(&mut args)?;
            finish(&args, 2)?;
            let [log, program] = args.as_slice() else {
                return Err(usage.into());
            };
            let over = |other: &str| same_file(Path::new(other), Path::new(log));
            if over(program) || config.as_deref().is_some_and(over) {
                return Err(format!(
                    "{log}: the journal would be written over a file it is made from"
                ));
            }
            let verdict = journal_check(program, &s)?;
            let name = Path::new(program)
                .file_name()
                .map_or_else(|| program.clone(), |n| n.to_string_lossy().into_owned());
            let seconds = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(|_| "the clock of the computer is before 1970".to_string())?
                .as_secs();
            let entry = journal::Entry {
                time: journal::utc(seconds),
                sha256: verdict.sha256.clone(),
                passed: verdict.passes(),
                program: journal::field("the name of the program", &name)?,
                material: journal::field("--material", &material)?,
                who: journal::field("--who", &who)?,
                note: journal::field("--note", &note)?,
            };
            let text =
                journal::append(&journal_text(log)?, &entry).map_err(|e| format!("{log}: {e}"))?;
            write_atomic(Path::new(log), &text)?;
            println!(
                "{}: {}",
                journal::Word::Noted.text(lang),
                entry_line(&entry, lang)
            );
            Ok(())
        }
        _ => Err(usage.into()),
    }
}

pub fn record_job(mut args: Vec<String>) -> Result<(), String> {
    let (s, config) = machine(&mut args)?;
    let name = flag(&mut args, "--material")?.ok_or("record needs --material NAME")?;
    let mut m = Measured::default();
    if let Some(v) = flag(&mut args, "--power")? {
        let power = num(&v, "--power")?;
        safety::check_power("the power", power, s.machine.max_power_percent)?;
        m.power = Some(power);
    }
    if let Some(v) = flag(&mut args, "--speed")? {
        let speed = num(&v, "--speed")?;
        safety::check_speed("the speed", speed, s.machine.max_speed_mm_min)?;
        m.speed = Some(speed);
    }
    if let Some(v) = flag(&mut args, "--passes")? {
        m.passes = Some(whole(&v, "--passes")?);
    }
    if let Some(v) = flag(&mut args, "--kerf")? {
        m.kerf = Some(num(&v, "--kerf")?);
    }
    let strips = flag(&mut args, "--strips")?
        .map(|v| whole(&v, "--strips"))
        .transpose()?;
    match flag(&mut args, "--gap")? {
        Some(v) => {
            if m.kerf.is_some() {
                return Err("--kerf and --gap cannot be given together".into());
            }
            let width = kerf_from_gap(num(&v, "--gap")?, strips.unwrap_or(10))?;
            m.kerf = Some((width * 1000.0).round() / 1000.0);
        }
        None if strips.is_some() => return Err("--strips needs --gap".into()),
        None => {}
    }
    let replace = switch(&mut args, "--replace");
    finish(&args, 1)?;
    let path = args.first().ok_or("record needs a library file")?;
    if config
        .as_deref()
        .is_some_and(|c| same_file(Path::new(c), Path::new(path)))
    {
        return Err(format!(
            "{path}: this is the file of settings, not a library"
        ));
    }
    let text = libedit::read_text(Path::new(path))?;
    let made = libedit::record(&text, &name, &m, replace).map_err(|e| format!("{path}: {e}"))?;
    if !made.clashes.is_empty() {
        let list: Vec<String> = made
            .clashes
            .iter()
            .map(|c| format!("{} {} -> {}", c.key, c.old, c.new))
            .collect();
        return Err(format!(
            "{path}: nothing was written: the material '{name}' has other values ({}); give --replace to write over them",
            list.join(", ")
        ));
    }
    if made.changed.is_empty() {
        println!("the material '{name}' says that already: nothing was written");
        return Ok(());
    }
    write_atomic(Path::new(path), &made.text)?;
    println!(
        "material '{name}' {} in {path}: {} (marked verified = off)",
        if made.added { "added" } else { "updated" },
        made.changed.join(", ")
    );
    Ok(())
}

/// `merge`: the materials of another library brought into one.
pub fn merge_job(mut args: Vec<String>) -> Result<(), String> {
    let keep = switch(&mut args, "--keep-mine");
    let take = switch(&mut args, "--take-theirs");
    let both = switch(&mut args, "--keep-both");
    let on_clash = match (keep, take, both) {
        (true, false, false) => OnClash::KeepMine,
        (false, true, false) => OnClash::TakeTheirs,
        (false, false, true) => OnClash::KeepBoth,
        (false, false, false) => OnClash::Stop,
        _ => return Err("give only one of --keep-mine, --take-theirs and --keep-both".into()),
    };
    finish(&args, 2)?;
    let (Some(path), Some(other)) = (args.first(), args.get(1)) else {
        return Err("merge needs the library and the other library".into());
    };
    let mine = libedit::read_text(Path::new(path))?;
    let theirs = libedit::read_text(Path::new(other))?;
    let made = libedit::merge(&mine, &theirs, on_clash).map_err(|e| format!("{path}: {e}"))?;
    if made.stopped {
        return Err(format!(
            "{path}: nothing was written: both libraries have these materials with other values: {}; give --keep-mine, --take-theirs or --keep-both",
            made.clashed.join(", ")
        ));
    }
    if made.text != mine {
        write_atomic(Path::new(path), &made.text)?;
    }
    let replaced = if on_clash == OnClash::TakeTheirs {
        made.clashed.len()
    } else {
        0
    };
    println!(
        "{path}: {} added, {replaced} replaced, {} kept as they were (what came in is marked verified = off)",
        made.added.len(),
        made.same.len() + made.clashed.len() - replaced
    );
    Ok(())
}
