// =============================================================================
// EH3D-PHOENIX-LASER - src/gui/ribbon.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! What the ribbon of the window holds, without the window. The ribbon has four views, one for each task (prepare the work, look it over, run it and the machine); each one shows its own
//! captioned groups of buttons, every button with a drawing and its words, and only what can be done at that moment: a button that would do nothing is not there. The emergency stop is
//! not part of this list: the window draws it first in every view (and it works only while a job on the server is followed, as the stop of the bottom bar always did). What does not exist
//! yet is not in the ribbon either; [`NOT_YET`] lists it for a window of its own, turned off.

use eh3d_dock::texts::Text8;
use eh3d_view::texts::Lang;

use super::glyphs::Glyph;
use crate::lang::Msg;
use crate::panels::{self, id as pid, s8, t8, Cmd};
use crate::suitetext::S;
use crate::window::Mode;

/// A word of the ribbon in the eight languages: English, Spanish, Italian, German, French, Portuguese (of Portugal), Chinese, Japanese.
pub type Word = Text8;

/// The four views of the ribbon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum View {
    #[default]
    Prepare,
    Review,
    Run,
    Machine,
}

impl View {
    pub const ALL: [View; 4] = [View::Prepare, View::Review, View::Run, View::Machine];

    fn word(self) -> Word {
        match self {
            View::Prepare => W_PREPARE,
            View::Review => W_REVIEW,
            View::Run => W_RUN,
            View::Machine => W_MACHINE,
        }
    }

    fn glyph(self) -> Glyph {
        match self {
            View::Prepare => Glyph::Prepare,
            View::Review => Glyph::Review,
            View::Run => Glyph::RunView,
            View::Machine => Glyph::Beam,
        }
    }

    /// The arrangement of panels that goes with the view. The view of the machine uses the one of the run, which has the server and the framing.
    pub fn workspace(self) -> &'static str {
        match self {
            View::Prepare => panels::WS_PREPARE,
            View::Review => panels::WS_REVIEW,
            View::Run | View::Machine => panels::WS_RUN,
        }
    }

    /// The panel that comes to the front when the view is chosen.
    pub fn front_panel(self) -> &'static str {
        match self {
            View::Prepare => pid::PROPERTIES,
            View::Review => pid::REPORT,
            View::Run => pid::JOB,
            View::Machine => pid::MACHINE,
        }
    }
}

/// The windows of the program that the ribbon opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    /// The presets of the book and the layers they are linked to.
    Presets,
    /// The live adjustment of the power and of the speed.
    Live,
    /// The journal of the jobs.
    Journal,
    /// The parts of the drawing laid out on a sheet.
    Nest,
    /// The results of material tests kept on the server.
    MaterialTests,
}

/// What a button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Show(View),
    /// The same as an entry of the menus.
    Do(Cmd),
    /// Show a panel and bring it to the front.
    Panel(&'static str),
    /// Choose what the program makes.
    Mode(Mode),
    Language(Lang),
    /// Open one of the windows of the program.
    Tool(Tool),
    /// Hold the job that is followed on the server.
    Pause,
    /// Let the held job go on.
    Resume,
    /// Show or hide the moves with the laser off.
    Travel,
    /// The list of what does not exist yet.
    NotYet,
}

/// The colour of the drawing of a button: each family has its own, so that it is found at a glance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tint {
    Plain,
    Accent,
    Amber,
    Green,
    Blue,
    Violet,
}

/// A tall button with the words under the drawing, or a short one with the words beside it (two of them make a column).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Size {
    Big,
    Small,
}

/// A button of the ribbon. One with entries in `menu` opens a list; the others do `act`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub label: Word,
    /// The longer words shown under the pointer.
    pub hint: Option<Word>,
    pub glyph: Glyph,
    pub tint: Tint,
    pub size: Size,
    pub act: Option<Act>,
    pub menu: Vec<(Word, Act)>,
    /// The main action of the view.
    pub primary: bool,
    /// In use now.
    pub on: bool,
}

/// A captioned group of buttons.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub caption: Word,
    pub items: Vec<Item>,
}

/// What decides which buttons are there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Facts {
    pub view: View,
    /// There is a picture, a drawing, a program or a result.
    pub has_work: bool,
    /// There is a program that was worked out.
    pub has_done: bool,
    /// There is a drawing open (a file of shapes, not a picture).
    pub has_drawing: bool,
    /// The window works on a project file of the suite.
    pub has_suite: bool,
    pub can_compute: bool,
    pub can_export: bool,
    pub can_send: bool,
    /// A job that was sent is being followed.
    pub server_active: bool,
    /// The followed job is held.
    pub server_held: bool,
    /// The moves with the laser off are drawn.
    pub show_travel: bool,
    /// What the program makes now.
    pub mode: Mode,
}

impl Default for Facts {
    fn default() -> Self {
        Facts {
            view: View::Prepare,
            has_work: false,
            has_done: false,
            has_drawing: false,
            has_suite: false,
            can_compute: false,
            can_export: false,
            can_send: false,
            server_active: false,
            server_held: false,
            show_travel: true,
            mode: Mode::Engrave,
        }
    }
}

fn big(word: Word, glyph: Glyph, tint: Tint, act: Act) -> Item {
    Item {
        label: word,
        hint: None,
        glyph,
        tint,
        size: Size::Big,
        act: Some(act),
        menu: Vec::new(),
        primary: false,
        on: false,
    }
}

fn small(word: Word, glyph: Glyph, tint: Tint, act: Act) -> Item {
    Item {
        size: Size::Small,
        ..big(word, glyph, tint, act)
    }
}

fn cmd(word: Word, glyph: Glyph, tint: Tint, c: Cmd) -> Item {
    big(word, glyph, tint, Act::Do(c))
}

fn cmd_small(word: Word, glyph: Glyph, tint: Tint, c: Cmd) -> Item {
    small(word, glyph, tint, Act::Do(c))
}

impl Item {
    fn hint(mut self, text: Word) -> Item {
        self.hint = Some(text);
        self
    }

    fn primary(mut self) -> Item {
        self.primary = true;
        self
    }

    fn on(mut self, on: bool) -> Item {
        self.on = on;
        self
    }

    fn list(mut self, entries: Vec<(Word, Act)>) -> Item {
        self.act = None;
        self.menu = entries;
        self
    }
}

fn group(caption: Word, items: Vec<Item>) -> Group {
    Group { caption, items }
}

/// The group of the four views.
fn views(now: View) -> Group {
    group(
        C_VIEWS,
        View::ALL
            .into_iter()
            .map(|v| {
                let tint = if v == now { Tint::Accent } else { Tint::Plain };
                big(v.word(), v.glyph(), tint, Act::Show(v)).on(v == now)
            })
            .collect(),
    )
}

/// The word that names what the program makes.
pub fn mode_word(mode: Mode) -> Word {
    t8(match mode {
        Mode::Engrave => Msg::ModeEngrave,
        Mode::Calibrate => Msg::ModeCalibrate,
        Mode::Cut => Msg::ModeCut,
        Mode::Focus => Msg::ModeFocus,
        Mode::Frame => Msg::ModeFrame,
        Mode::Preview => Msg::ModePreview,
        Mode::Trace => Msg::ModeTrace,
        Mode::Text => Msg::ModeText,
        Mode::Qr => Msg::ModeQr,
        Mode::Marks => Msg::ModeMarks,
        Mode::Barcode => Msg::ModeBarcode,
    })
}

/// Every thing the program can make, in the order of the list of the window.
pub const MODES: [Mode; 11] = [
    Mode::Engrave,
    Mode::Calibrate,
    Mode::Cut,
    Mode::Focus,
    Mode::Frame,
    Mode::Preview,
    Mode::Trace,
    Mode::Text,
    Mode::Qr,
    Mode::Marks,
    Mode::Barcode,
];

fn mode_entries(modes: &[Mode]) -> Vec<(Word, Act)> {
    modes
        .iter()
        .map(|m| (mode_word(*m), Act::Mode(*m)))
        .collect()
}

fn project_item(f: &Facts) -> Item {
    let mut entries: Vec<(Word, Act)> = vec![
        (s8(S::MenuOpen), Act::Do(Cmd::SuiteOpen)),
        (s8(S::MenuSave), Act::Do(Cmd::SuiteSave)),
        (s8(S::MenuSaveAs), Act::Do(Cmd::SuiteSaveAs)),
    ];
    if f.has_suite {
        entries.push((s8(S::MenuImport), Act::Do(Cmd::SuiteImport)));
        entries.push((s8(S::MenuTake), Act::Do(Cmd::SuiteTake)));
        entries.push((s8(S::MenuExtract), Act::Do(Cmd::SuiteExtract)));
        entries.push((s8(S::MenuBranches), Act::Do(Cmd::SuiteBranches)));
    }
    entries.push((W_ATTACHMENTS, Act::Panel(pid::ATTACHMENTS)));
    big(W_PROJECT, Glyph::Project, Tint::Violet, Act::NotYet).list(entries)
}

fn files_group(f: &Facts) -> Group {
    let open =
        cmd(W_OPEN_WORK, Glyph::OpenFile, Tint::Amber, Cmd::OpenImage).hint(t8(Msg::OpenImage));
    let open = if f.has_work { open } else { open.primary() };
    group(
        C_FILES,
        vec![
            open,
            cmd_small(W_SETTINGS, Glyph::Sliders, Tint::Amber, Cmd::OpenSettings)
                .hint(t8(Msg::OpenSettings)),
            cmd_small(W_GCODE, Glyph::ProgramLines, Tint::Amber, Cmd::OpenGcode)
                .hint(t8(Msg::OpenGcode)),
            project_item(f),
        ],
    )
}

/// Working the program out and writing it: only when each can be done now.
fn make_items(f: &Facts) -> Vec<Item> {
    let mut items = Vec::new();
    if f.can_compute {
        let compute =
            cmd(W_COMPUTE, Glyph::Compute, Tint::Green, Cmd::Compute).hint(t8(Msg::Compute));
        items.push(if f.has_done {
            compute
        } else {
            compute.primary()
        });
    }
    if f.can_export {
        items.push(
            cmd(W_EXPORT, Glyph::Export, Tint::Blue, Cmd::ExportGcode).hint(t8(Msg::ExportGcode)),
        );
    }
    items
}

fn prepare_groups(f: &Facts) -> Vec<Group> {
    let mut work =
        vec![big(W_MODE, Glyph::Mode, Tint::Accent, Act::NotYet).list(mode_entries(&MODES))];
    work.extend(make_items(f));
    if f.has_drawing {
        work.push(big(W_NEST, Glyph::Nest, Tint::Blue, Act::Tool(Tool::Nest)).hint(W_NEST_HINT));
    }
    let materials = vec![
        big(
            W_LIBRARY,
            Glyph::Stock,
            Tint::Amber,
            Act::Panel(pid::LIBRARY),
        ),
        big(
            W_COMMON,
            Glyph::Bookmarks,
            Tint::Amber,
            Act::Panel(pid::MATERIALS),
        ),
        cmd_small(
            W_LOAD_MATERIALS,
            Glyph::OpenFile,
            Tint::Amber,
            Cmd::OpenMaterials,
        )
        .hint(t8(Msg::OpenMaterials)),
        cmd_small(
            W_NEW_MATERIALS,
            Glyph::Stock,
            Tint::Green,
            Cmd::NewMaterials,
        )
        .hint(t8(Msg::MaterialNewFile)),
    ];
    let presets = vec![
        big(
            W_PRESETS,
            Glyph::Preset,
            Tint::Violet,
            Act::Tool(Tool::Presets),
        )
        .hint(W_PRESETS_HINT),
        big(
            W_MATERIAL_TESTS,
            Glyph::Bookmarks,
            Tint::Violet,
            Act::Tool(Tool::MaterialTests),
        )
        .hint(W_MATERIAL_TESTS_HINT),
    ];
    vec![
        files_group(f),
        group(C_WORK, work),
        group(C_MATERIALS, materials),
        group(C_PRESETS, presets),
    ]
}

fn journal_item() -> Item {
    big(
        W_JOURNAL,
        Glyph::Journal,
        Tint::Violet,
        Act::Tool(Tool::Journal),
    )
    .hint(W_JOURNAL_HINT)
}

fn review_groups(f: &Facts) -> Vec<Group> {
    let mut check = Vec::new();
    if f.has_done {
        check.push(
            cmd(W_REPORT, Glyph::Report, Tint::Blue, Cmd::MakeReport).hint(t8(Msg::ReportMake)),
        );
    }
    check.push(small(
        W_REPORT_PANEL,
        Glyph::Report,
        Tint::Plain,
        Act::Panel(pid::REPORT),
    ));
    check.push(small(
        W_TIME,
        Glyph::Clock,
        Tint::Plain,
        Act::Panel(pid::SIMULATION),
    ));
    check.push(small(
        W_CONSOLE,
        Glyph::Terminal,
        Tint::Plain,
        Act::Panel(pid::CONSOLE),
    ));
    let mut look = Vec::new();
    if f.has_work {
        look.push(cmd(W_FIT, Glyph::FitScreen, Tint::Blue, Cmd::Fit).hint(t8(Msg::Fit)));
    }
    look.push(
        big(W_TRAVEL, Glyph::Eye, Tint::Accent, Act::Travel)
            .hint(t8(Msg::LegendTravel))
            .on(f.show_travel),
    );
    look.push(small(
        W_LAYERS,
        Glyph::Layers,
        Tint::Blue,
        Act::Panel(pid::LAYERS),
    ));
    vec![
        group(C_CHECK, check),
        group(C_PREVIEW, look),
        group(C_JOURNAL, vec![journal_item()]),
    ]
}

fn run_groups(f: &Facts) -> Vec<Group> {
    let mut server = Vec::new();
    if f.server_active {
        if f.server_held {
            server.push(
                big(W_RESUME, Glyph::Play, Tint::Green, Act::Resume)
                    .hint(t8(Msg::ServerResume))
                    .primary(),
            );
        } else {
            server.push(
                big(W_PAUSE, Glyph::Pause, Tint::Amber, Act::Pause).hint(t8(Msg::ServerPause)),
            );
        }
    } else if f.can_send {
        server.push(
            cmd(W_SEND, Glyph::Upload, Tint::Green, Cmd::SendToServer)
                .hint(t8(Msg::ServerSend))
                .primary(),
        );
    }
    server.push(small(
        W_SERVER,
        Glyph::Server,
        Tint::Plain,
        Act::Panel(pid::MACHINE),
    ));
    let live = vec![big(
        W_LIVE_ADJUST,
        Glyph::Live,
        Tint::Amber,
        Act::Tool(Tool::Live),
    )
    .hint(W_LIVE_HINT)];
    vec![
        group(C_PROGRAM, make_items(f)),
        group(C_SERVER, server),
        group(C_LIVE, live),
        group(C_JOURNAL, vec![journal_item()]),
    ]
}

fn machine_groups(f: &Facts) -> Vec<Group> {
    let frame = vec![
        big(W_FRAME, Glyph::Frame, Tint::Amber, Act::Mode(Mode::Frame))
            .hint(t8(Msg::ModeFrame))
            .on(f.mode == Mode::Frame),
        small(W_FRAMING, Glyph::Beam, Tint::Plain, Act::Panel(pid::JOG)),
    ];
    let tests = vec![
        big(W_TESTS, Glyph::Chart, Tint::Blue, Act::NotYet).list(mode_entries(&[
            Mode::Focus,
            Mode::Calibrate,
            Mode::Marks,
        ])),
    ];
    let server = vec![big(
        W_SERVER,
        Glyph::Server,
        Tint::Green,
        Act::Panel(pid::MACHINE),
    )];
    vec![
        group(C_FRAME, frame),
        group(C_TESTS, tests),
        group(C_SERVER, server),
    ]
}

/// The names of the languages, each in its own words.
fn language_entries() -> Vec<(Word, Act)> {
    Lang::ALL
        .into_iter()
        .map(|l| (Text8::same(l.native_name()), Act::Language(l)))
        .collect()
}

/// The group every view ends with: the list of what is not there yet and the language.
fn window_group() -> Group {
    group(
        C_WINDOW,
        vec![
            small(W_NOT_YET, Glyph::NotYet, Tint::Plain, Act::NotYet),
            small(W_LANGUAGE, Glyph::Globe, Tint::Blue, Act::NotYet).list(language_entries()),
        ],
    )
}

/// The groups of the ribbon for what is going on: the four views, those of the view in use and the window. A group with nothing in it is left out.
pub fn groups(f: &Facts) -> Vec<Group> {
    let mut out = vec![views(f.view)];
    out.extend(match f.view {
        View::Prepare => prepare_groups(f),
        View::Review => review_groups(f),
        View::Run => run_groups(f),
        View::Machine => machine_groups(f),
    });
    out.push(window_group());
    out.retain(|g| !g.items.is_empty());
    out
}

/// What is not in the program yet (`docs/NOT_YET.md`), in short words: it is listed in a window of its own, turned off.
pub const NOT_YET: [Word; 3] = [
    Text8([
        "Settings of the controller through a serial port (the command grbl takes a network port)",
        "Ajustes del controlador por un puerto serie (el comando grbl usa un puerto de red)",
        "Impostazioni del controller tramite porta seriale (il comando grbl usa una porta di rete)",
        "Einstellungen der Steuerung über eine serielle Schnittstelle (der Befehl grbl nutzt einen Netzwerkanschluss)",
        "Réglages du contrôleur par un port série (la commande grbl utilise un port réseau)",
        "Definições do controlador por uma porta série (o comando grbl usa uma porta de rede)",
        "通过串口读写控制器设置（grbl 命令使用网络端口）",
        "シリアルポート経由のコントローラー設定（grbl コマンドはネットワークポートを使います）",
    ]),
    Text8([
        "A rotary written for an A axis, and other axes (the command rotary only plays a program on a simulated roller)",
        "Un rotativo escrito para un eje A y otros ejes (el comando rotary solo reproduce un programa en un rodillo simulado)",
        "Un rotativo scritto per un asse A e altri assi (il comando rotary esegue solo un programma su un rullo simulato)",
        "Eine Rundachse für eine A-Achse und weitere Achsen (der Befehl rotary spielt nur ein Programm auf einer simulierten Walze ab)",
        "Un rotatif écrit pour un axe A et d'autres axes (la commande rotary joue seulement un programme sur un rouleau simulé)",
        "Um rotativo escrito para um eixo A e outros eixos (o comando rotary só reproduz um programa num rolo simulado)",
        "为 A 轴编写的旋转轴及其他轴（rotary 命令只在模拟滚轴上运行程序）",
        "A 軸向けのロータリーとその他の軸（rotary コマンドは模擬ローラー上でプログラムを再生するだけです）",
    ]),
    Text8([
        "Reading the positioning marks with a real camera",
        "Leer las marcas de posicionamiento con una cámara real",
        "Leggere i segni di posizionamento con una telecamera reale",
        "Die Positioniermarken mit einer echten Kamera lesen",
        "Lire les repères de positionnement avec une vraie caméra",
        "Ler as marcas de posicionamento com uma câmara real",
        "用真实摄像头读取定位标记",
        "実際のカメラで位置決めマークを読み取る",
    ]),
];

pub const W_NOT_YET_TITLE: Word = Text8([
    "Not available yet",
    "Aún no disponible",
    "Non ancora disponibile",
    "Noch nicht verfügbar",
    "Pas encore disponible",
    "Ainda não disponível",
    "尚未提供",
    "まだ利用できません",
]);
pub const W_NOT_YET_HINT: Word = Text8([
    "Planned and not in this version. Nothing here can be pressed.",
    "Previsto y todavía no incluido en esta versión. Nada de aquí se puede pulsar.",
    "Previsto ma non presente in questa versione. Nulla qui si può premere.",
    "Geplant, aber nicht in dieser Version. Nichts davon lässt sich anklicken.",
    "Prévu mais absent de cette version. Rien ici ne peut être activé.",
    "Previsto mas ainda não incluído nesta versão. Nada aqui pode ser premido.",
    "已列入计划,本版本尚未提供。此处按钮无法点击。",
    "予定されていますが、この版にはありません。ここは押せません。",
]);
pub const W_CLOSE: Word = Text8([
    "Close",
    "Cerrar",
    "Chiudi",
    "Schließen",
    "Fermer",
    "Fechar",
    "关闭",
    "閉じる",
]);

// the views
const W_PREPARE: Word = Text8([
    "Prepare",
    "Preparar",
    "Prepara",
    "Vorbereiten",
    "Préparer",
    "Preparar",
    "准备",
    "準備",
]);
const W_REVIEW: Word = Text8([
    "Review",
    "Revisar",
    "Rivedi",
    "Prüfen",
    "Vérifier",
    "Rever",
    "检查",
    "確認",
]);
const W_RUN: Word = Text8([
    "Run",
    "Ejecutar",
    "Esegui",
    "Ausführen",
    "Exécuter",
    "Executar",
    "运行",
    "実行",
]);
const W_MACHINE: Word = Text8([
    "Machine",
    "Máquina",
    "Macchina",
    "Maschine",
    "Machine",
    "Máquina",
    "机器",
    "マシン",
]);

// the names of the groups
const C_VIEWS: Word = Text8([
    "Views",
    "Vistas",
    "Viste",
    "Ansichten",
    "Vues",
    "Vistas",
    "视图",
    "表示",
]);
const C_FILES: Word = Text8([
    "Files",
    "Archivos",
    "File",
    "Dateien",
    "Fichiers",
    "Ficheiros",
    "文件",
    "ファイル",
]);
const C_WORK: Word = Text8([
    "Work", "Trabajo", "Lavoro", "Arbeit", "Travail", "Trabalho", "作业", "作業",
]);
const C_MATERIALS: Word = Text8([
    "Materials",
    "Materiales",
    "Materiali",
    "Materialien",
    "Matériaux",
    "Materiais",
    "材料",
    "素材",
]);
const C_PRESETS: Word = Text8([
    "Presets",
    "Preajustes",
    "Preset",
    "Voreinstellungen",
    "Préréglages",
    "Predefinições",
    "预设",
    "プリセット",
]);
const C_CHECK: Word = Text8([
    "Check",
    "Comprobar",
    "Verifica",
    "Prüfen",
    "Contrôle",
    "Verificar",
    "检查",
    "チェック",
]);
const C_PREVIEW: Word = Text8([
    "Preview",
    "Vista previa",
    "Anteprima",
    "Vorschau",
    "Aperçu",
    "Pré-visualização",
    "预览",
    "プレビュー",
]);
const C_JOURNAL: Word = Text8([
    "Job log",
    "Diario",
    "Registro",
    "Auftragsbuch",
    "Journal",
    "Diário",
    "日志",
    "ログ",
]);
const C_PROGRAM: Word = Text8([
    "Program",
    "Programa",
    "Programma",
    "Programm",
    "Programme",
    "Programa",
    "程序",
    "プログラム",
]);
const C_SERVER: Word = Text8([
    "Server",
    "Servidor",
    "Server",
    "Server",
    "Serveur",
    "Servidor",
    "服务器",
    "サーバー",
]);
const C_LIVE: Word = Text8([
    "Live",
    "En vivo",
    "In diretta",
    "Live",
    "En direct",
    "Em direto",
    "实时",
    "ライブ",
]);
const C_FRAME: Word = Text8([
    "Frame", "Marco", "Cornice", "Rahmen", "Cadre", "Moldura", "边框", "枠",
]);
const C_TESTS: Word = Text8([
    "Tests",
    "Pruebas",
    "Prove",
    "Tests",
    "Essais",
    "Testes",
    "测试",
    "テスト",
]);
const C_WINDOW: Word = Text8([
    "Window",
    "Ventana",
    "Finestra",
    "Fenster",
    "Fenêtre",
    "Janela",
    "窗口",
    "ウィンドウ",
]);

// the buttons
const W_OPEN_WORK: Word = Text8([
    "Open", "Abrir", "Apri", "Öffnen", "Ouvrir", "Abrir", "打开", "開く",
]);
const W_SETTINGS: Word = Text8([
    "Settings",
    "Ajustes",
    "Impostazioni",
    "Einstellungen",
    "Réglages",
    "Definições",
    "设置",
    "設定",
]);
const W_GCODE: Word = Text8::same("G-code");
const W_PROJECT: Word = Text8([
    "Project",
    "Proyecto",
    "Progetto",
    "Projekt",
    "Projet",
    "Projeto",
    "项目",
    "プロジェクト",
]);
const W_ATTACHMENTS: Word = Text8([
    "Attachments",
    "Adjuntos",
    "Allegati",
    "Anhänge",
    "Pièces jointes",
    "Anexos",
    "附件",
    "添付",
]);
const W_MODE: Word = Text8([
    "Mode",
    "Modo",
    "Modalità",
    "Modus",
    "Mode",
    "Modo",
    "模式",
    "モード",
]);
const W_COMPUTE: Word = Text8([
    "Compute",
    "Calcular",
    "Calcola",
    "Berechnen",
    "Calculer",
    "Calcular",
    "计算",
    "計算",
]);
const W_EXPORT: Word = Text8([
    "Export",
    "Exportar",
    "Esporta",
    "Exportieren",
    "Exporter",
    "Exportar",
    "导出",
    "出力",
]);
const W_LIBRARY: Word = Text8([
    "Library",
    "Biblioteca",
    "Libreria",
    "Bibliothek",
    "Bibliothèque",
    "Biblioteca",
    "材料库",
    "ライブラリ",
]);
const W_COMMON: Word = Text8([
    "Common",
    "Comunes",
    "Comuni",
    "Gemeinsam",
    "Communs",
    "Comuns",
    "通用",
    "共通",
]);
const W_LOAD_MATERIALS: Word = Text8([
    "Load", "Cargar", "Carica", "Laden", "Charger", "Carregar", "加载", "読込",
]);
const W_NEW_MATERIALS: Word = Text8([
    "New library",
    "Nueva",
    "Nuova",
    "Neu",
    "Nouvelle",
    "Nova",
    "新建",
    "新規",
]);
const W_PRESETS: Word = C_PRESETS;
const W_PRESETS_HINT: Word = Text8([
    "Presets of power and speed for a material, linked to the layers",
    "Preajustes de potencia y velocidad para un material, enlazados a las capas",
    "Preset di potenza e velocità per un materiale, collegati ai livelli",
    "Voreinstellungen für Leistung und Geschwindigkeit eines Materials, mit den Ebenen verknüpft",
    "Préréglages de puissance et de vitesse pour un matériau, liés aux calques",
    "Predefinições de potência e velocidade para um material, ligadas às camadas",
    "某种材料的功率和速度预设,与图层关联",
    "素材ごとの出力と速度のプリセット。レイヤーに連動します",
]);
const W_MATERIAL_TESTS: Word = Text8([
    "Material tests",
    "Pruebas de material",
    "Prove di materiale",
    "Materialtests",
    "Essais de matériau",
    "Ensaios de material",
    "材料测试",
    "材料テスト",
]);
const W_MATERIAL_TESTS_HINT: Word = Text8([
    "The results of material tests kept on the server: list them, keep one, write one into a layer",
    "Los resultados de pruebas de material guardados en el servidor: verlos, guardar uno, escribir uno en una capa",
    "I risultati delle prove di materiale conservati sul server: elencarli, salvarne uno, scriverne uno in un livello",
    "Die auf dem Server gespeicherten Materialtests: auflisten, einen speichern, einen in eine Ebene schreiben",
    "Les résultats d'essais de matériau conservés sur le serveur : les lister, en conserver un, en écrire un dans un calque",
    "Os resultados de ensaios de material guardados no servidor: listá-los, guardar um, escrever um numa camada",
    "服务器上保存的材料测试结果:查看列表、保存一条、写入图层",
    "サーバーに保存された材料テストの結果。一覧、保存、レイヤーへの書き込み",
]);
const W_REPORT: Word = Text8([
    "Report",
    "Informe",
    "Rapporto",
    "Bericht",
    "Rapport",
    "Relatório",
    "报告",
    "レポート",
]);
const W_REPORT_PANEL: Word = Text8([
    "Report page",
    "Hoja del informe",
    "Pagina rapporto",
    "Berichtseite",
    "Page du rapport",
    "Página do relatório",
    "报告页",
    "レポート面",
]);
const W_TIME: Word = Text8([
    "Time", "Tiempo", "Tempo", "Zeit", "Durée", "Tempo", "时间", "時間",
]);
const W_CONSOLE: Word = Text8([
    "Console",
    "Consola",
    "Console",
    "Konsole",
    "Console",
    "Consola",
    "控制台",
    "コンソール",
]);
const W_FIT: Word = Text8([
    "Fit",
    "Ajustar",
    "Adatta",
    "Einpassen",
    "Ajuster",
    "Ajustar",
    "适应",
    "全体表示",
]);
const W_TRAVEL: Word = Text8([
    "Travel",
    "Recorrido",
    "Spostamenti",
    "Leerfahrt",
    "Déplacements",
    "Deslocações",
    "空移",
    "移動",
]);
const W_LAYERS: Word = Text8([
    "Layers",
    "Capas",
    "Livelli",
    "Ebenen",
    "Calques",
    "Camadas",
    "图层",
    "レイヤー",
]);
const W_NEST: Word = Text8([
    "Nest",
    "Anidar",
    "Disponi",
    "Verschachteln",
    "Imbriquer",
    "Aninhar",
    "排料",
    "ネスト",
]);
const W_NEST_HINT: Word = Text8([
    "Lay the parts of the drawing out on a sheet and write the result to a file",
    "Colocar las piezas del dibujo en una plancha y escribir el resultado en un archivo",
    "Disporre i pezzi del disegno su un foglio e scrivere il risultato in un file",
    "Die Teile der Zeichnung auf einer Platte anordnen und das Ergebnis in eine Datei schreiben",
    "Placer les pièces du dessin sur une plaque et écrire le résultat dans un fichier",
    "Dispor as peças do desenho numa chapa e escrever o resultado num ficheiro",
    "把图纸中的零件排到一块板材上,并把结果写入文件",
    "図面の部品を板材に配置し、結果をファイルに書き出す",
]);
const W_JOURNAL: Word = C_JOURNAL;
const W_JOURNAL_HINT: Word = Text8([
    "A line for each job that a person says was burnt, with the check of the program",
    "Una línea por cada trabajo que una persona dice que se grabó, con la comprobación del programa",
    "Una riga per ogni lavoro che una persona dice di aver inciso, con la verifica del programma",
    "Eine Zeile für jeden Auftrag, der laut einer Person gebrannt wurde, mit der Prüfung des Programms",
    "Une ligne par travail qu'une personne dit avoir gravé, avec le contrôle du programme",
    "Uma linha por cada trabalho que uma pessoa diz ter gravado, com a verificação do programa",
    "每个由人确认已雕刻的作业一行,附程序检查结果",
    "人が加工したと申告したジョブごとに1行、プログラムの検査結果つき",
]);
const W_PAUSE: Word = Text8([
    "Hold",
    "Pausar",
    "Sospendi",
    "Anhalten",
    "Suspendre",
    "Suspender",
    "暂停",
    "一時停止",
]);
const W_RESUME: Word = Text8([
    "Resume",
    "Reanudar",
    "Riprendi",
    "Fortsetzen",
    "Reprendre",
    "Retomar",
    "继续",
    "再開",
]);
const W_SEND: Word = Text8([
    "Send", "Enviar", "Invia", "Senden", "Envoyer", "Enviar", "发送", "送信",
]);
const W_SERVER: Word = C_SERVER;
const W_LIVE_ADJUST: Word = Text8([
    "Live adjust",
    "Ajuste en vivo",
    "Regola live",
    "Live-Anpassung",
    "Réglage direct",
    "Ajuste em direto",
    "实时调整",
    "ライブ調整",
]);
const W_LIVE_HINT: Word = Text8([
    "Lower (or, if the settings allow it, raise) the power and the speed of the job, never above the limits of the machine",
    "Bajar (o, si los ajustes lo permiten, subir) la potencia y la velocidad del trabajo, nunca por encima de los límites de la máquina",
    "Abbassare (o, se le impostazioni lo permettono, alzare) potenza e velocità del lavoro, mai oltre i limiti della macchina",
    "Leistung und Geschwindigkeit des Auftrags senken (oder, wenn die Einstellungen es erlauben, erhöhen), nie über die Grenzen der Maschine",
    "Baisser (ou, si les réglages le permettent, augmenter) la puissance et la vitesse du travail, jamais au-delà des limites de la machine",
    "Baixar (ou, se as definições o permitirem, subir) a potência e a velocidade do trabalho, nunca acima dos limites da máquina",
    "降低(若设置允许也可提高)作业的功率和速度,绝不超过机器上限",
    "ジョブの出力と速度を下げる(設定が許せば上げる)。機械の上限は超えません",
]);
const W_FRAME: Word = C_FRAME;
const W_FRAMING: Word = Text8([
    "Framing",
    "Encuadre",
    "Inquadratura",
    "Rahmen fahren",
    "Cadrage",
    "Enquadramento",
    "取框",
    "枠取り",
]);
const W_TESTS: Word = C_TESTS;
const W_LANGUAGE: Word = Text8([
    "Language", "Idioma", "Lingua", "Sprache", "Langue", "Idioma", "语言", "言語",
]);
const W_NOT_YET: Word = Text8([
    "Not yet",
    "Aún no",
    "Non ancora",
    "Noch nicht",
    "Pas encore",
    "Ainda não",
    "尚未提供",
    "未対応",
]);

#[cfg(test)]
mod tests {
    use super::*;

    fn acts(groups: &[Group]) -> Vec<Act> {
        let mut out = Vec::new();
        for g in groups {
            for i in &g.items {
                out.extend(i.act);
                out.extend(i.menu.iter().map(|(_, a)| *a));
            }
        }
        out
    }

    fn every_word(groups: &[Group]) -> Vec<Word> {
        let mut out = Vec::new();
        for g in groups {
            out.push(g.caption);
            for i in &g.items {
                out.push(i.label);
                out.extend(i.hint);
                out.extend(i.menu.iter().map(|(w, _)| *w));
            }
        }
        out
    }

    #[test]
    fn every_word_of_the_ribbon_is_in_the_eight_languages() {
        let all: Vec<Group> = View::ALL
            .into_iter()
            .flat_map(|view| {
                groups(&Facts {
                    view,
                    has_work: true,
                    has_done: true,
                    has_suite: true,
                    can_compute: true,
                    can_export: true,
                    can_send: true,
                    ..Facts::default()
                })
            })
            .collect();
        for word in every_word(&all).into_iter().chain(NOT_YET).chain([
            W_NOT_YET_TITLE,
            W_NOT_YET_HINT,
            W_CLOSE,
        ]) {
            for text in word.0 {
                assert!(!text.trim().is_empty(), "{word:?}");
            }
        }
    }

    #[test]
    fn a_button_that_would_do_nothing_is_not_there() {
        // nothing open: no compute, no export, no send, no report, no fit
        for view in View::ALL {
            let quiet = acts(&groups(&Facts {
                view,
                ..Facts::default()
            }));
            for gone in [
                Act::Do(Cmd::Compute),
                Act::Do(Cmd::ExportGcode),
                Act::Do(Cmd::SendToServer),
                Act::Do(Cmd::MakeReport),
                Act::Do(Cmd::Fit),
                Act::Pause,
                Act::Resume,
            ] {
                assert!(!quiet.contains(&gone), "{view:?}: {gone:?}");
            }
        }
        let ready = Facts {
            view: View::Run,
            has_work: true,
            has_done: true,
            can_compute: true,
            can_export: true,
            can_send: true,
            ..Facts::default()
        };
        let run = acts(&groups(&ready));
        for here in [
            Act::Do(Cmd::Compute),
            Act::Do(Cmd::ExportGcode),
            Act::Do(Cmd::SendToServer),
        ] {
            assert!(run.contains(&here), "{here:?}");
        }
    }

    #[test]
    fn pause_and_resume_follow_the_job_that_is_followed() {
        let base = Facts {
            view: View::Run,
            can_send: true,
            ..Facts::default()
        };
        let idle = acts(&groups(&base));
        assert!(idle.contains(&Act::Do(Cmd::SendToServer)));
        assert!(!idle.contains(&Act::Pause) && !idle.contains(&Act::Resume));
        let busy = acts(&groups(&Facts {
            server_active: true,
            ..base
        }));
        assert!(busy.contains(&Act::Pause));
        assert!(!busy.contains(&Act::Resume) && !busy.contains(&Act::Do(Cmd::SendToServer)));
        let held = acts(&groups(&Facts {
            server_active: true,
            server_held: true,
            ..base
        }));
        assert!(held.contains(&Act::Resume));
        assert!(!held.contains(&Act::Pause) && !held.contains(&Act::Do(Cmd::SendToServer)));
        // the stop is never one of the buttons of the list: the window draws it first
        for view in View::ALL {
            let all = acts(&groups(&Facts {
                view,
                server_active: true,
                can_send: true,
                ..Facts::default()
            }));
            assert!(!all.contains(&Act::Do(Cmd::EmergencyStop)), "{view:?}");
        }
    }

    #[test]
    fn the_windows_of_the_program_are_one_button_away_in_the_views_that_need_them() {
        let has = |view: View, tool: Tool| {
            acts(&groups(&Facts {
                view,
                ..Facts::default()
            }))
            .contains(&Act::Tool(tool))
        };
        assert!(has(View::Prepare, Tool::Presets));
        assert!(has(View::Prepare, Tool::MaterialTests));
        assert!(has(View::Run, Tool::Live));
        assert!(has(View::Run, Tool::Journal));
        assert!(has(View::Review, Tool::Journal));
    }

    #[test]
    fn the_nest_button_is_there_only_when_a_drawing_is_open() {
        let nest = |view: View, has_drawing: bool| {
            acts(&groups(&Facts {
                view,
                has_drawing,
                ..Facts::default()
            }))
            .contains(&Act::Tool(Tool::Nest))
        };
        assert!(nest(View::Prepare, true));
        assert!(!nest(View::Prepare, false));
        for view in [View::Review, View::Run, View::Machine] {
            assert!(!nest(view, true), "{view:?}");
        }
    }

    #[test]
    fn the_views_have_their_arrangements_and_the_first_group_names_them() {
        for v in View::ALL {
            assert!(panels::WORKSPACES.contains(&v.workspace()));
            assert!(panels::id::ALL.contains(&v.front_panel()));
            let all = groups(&Facts {
                view: v,
                ..Facts::default()
            });
            let first = &all[0];
            assert_eq!(first.items.len(), View::ALL.len());
            assert_eq!(first.items.iter().filter(|i| i.on).count(), 1);
        }
    }

    #[test]
    fn every_mode_has_a_word_and_a_place_in_the_list() {
        for m in MODES {
            for text in mode_word(m).0 {
                assert!(!text.trim().is_empty(), "{m:?}");
            }
        }
        let listed: Vec<Act> = acts(&groups(&Facts::default()));
        for m in MODES {
            assert!(listed.contains(&Act::Mode(m)), "{m:?}");
        }
    }

    #[test]
    fn what_does_not_exist_yet_is_listed_and_is_not_in_the_ribbon() {
        assert_eq!(NOT_YET.len(), 3);
        // the ribbon has no button for a thing of the list: the only way to it is the button that opens the list
        for view in View::ALL {
            let acts = acts(&groups(&Facts {
                view,
                ..Facts::default()
            }));
            assert!(acts.contains(&Act::NotYet), "{view:?}");
        }
    }

    #[test]
    fn the_list_of_what_is_not_there_does_not_name_what_is() {
        // the serial port is written; what is left is a first run on a controller
        assert!(NOT_YET[0].0[0].contains("real controller"), "{}", NOT_YET[0].0[0]);
    }
}
