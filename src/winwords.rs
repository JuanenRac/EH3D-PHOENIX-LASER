// =============================================================================
// EH3D-PHOENIX-LASER - src/winwords.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! What the live adjustment, the journal, the layout on a sheet, the book of presets, the extra passes and the send of the window answer, in the eight languages.

use crate::lang::{fill, Lang};

/// One answer of the window. The sentences are in the order of [`Lang::ALL`] and take their values at `{0}`, `{1}` and so on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Word {
    BoxesNotNumbers,
    NoSuchLayer,
    PowerPercentNotNumber,
    SpeedPercentNotNumber,
    AdjustAsked,
    AdjustPut,
    ProgramNotKnown,
    JournalNotNamed,
    NoProgram,
    ProgramStale,
    JournalIsSettings,
    CheckNotMade,
    Clock,
    NotedPass,
    NotedFail,
    NoDrawing,
    OutNotNamed,
    OutExtension,
    OutIsDrawing,
    IsSettings,
    KeepsOwnData,
    NestDone,
    NestInHoles,
    SheetLargerThanBed,
    NothingLaidOut,
    Opened,
    NotOpened,
    NumberBad,
    NumberNotFinite,
    SheetWidth,
    SheetHeight,
    Gap,
    Margin,
    NotText,
    BookNotOwn,
    BookIsSettings,
    NoLayerInTable,
    SkippedNoPreset,
    NoPresetChosen,
    NotLinked,
    PowerNotNumber,
    SpeedNotNumber,
    PassesNotWhole,
    NotCompared,
    OpenDrawingFirst,
    SublayerThere,
    TooManySublayers,
    NameMaterial,
    StripsEmpty,
    ServerNeeded,
    TokenEmpty,
    ProgramChanged,
    Hazard,
    NotNumberAt,
    NotWholeAt,
    BoxEmptyAt,
    NoMaterialNamed,
    NoMaterialEdited,
    BurnsNothing,
    LimitsInvalid,
}

impl Word {
    pub const ALL: [Word; 60] = [
        Word::BoxesNotNumbers,
        Word::NoSuchLayer,
        Word::PowerPercentNotNumber,
        Word::SpeedPercentNotNumber,
        Word::AdjustAsked,
        Word::AdjustPut,
        Word::ProgramNotKnown,
        Word::JournalNotNamed,
        Word::NoProgram,
        Word::ProgramStale,
        Word::JournalIsSettings,
        Word::CheckNotMade,
        Word::Clock,
        Word::NotedPass,
        Word::NotedFail,
        Word::NoDrawing,
        Word::OutNotNamed,
        Word::OutExtension,
        Word::OutIsDrawing,
        Word::IsSettings,
        Word::KeepsOwnData,
        Word::NestDone,
        Word::NestInHoles,
        Word::SheetLargerThanBed,
        Word::NothingLaidOut,
        Word::Opened,
        Word::NotOpened,
        Word::NumberBad,
        Word::NumberNotFinite,
        Word::SheetWidth,
        Word::SheetHeight,
        Word::Gap,
        Word::Margin,
        Word::NotText,
        Word::BookNotOwn,
        Word::BookIsSettings,
        Word::NoLayerInTable,
        Word::SkippedNoPreset,
        Word::NoPresetChosen,
        Word::NotLinked,
        Word::PowerNotNumber,
        Word::SpeedNotNumber,
        Word::PassesNotWhole,
        Word::NotCompared,
        Word::OpenDrawingFirst,
        Word::SublayerThere,
        Word::TooManySublayers,
        Word::NameMaterial,
        Word::StripsEmpty,
        Word::ServerNeeded,
        Word::TokenEmpty,
        Word::ProgramChanged,
        Word::Hazard,
        Word::NotNumberAt,
        Word::NotWholeAt,
        Word::BoxEmptyAt,
        Word::NoMaterialNamed,
        Word::NoMaterialEdited,
        Word::BurnsNothing,
        Word::LimitsInvalid,
    ];

    pub fn tr(self, lang: Lang) -> &'static str {
        self.words()[lang as usize]
    }

    /// The sentence with its values in place.
    pub fn with(self, lang: Lang, values: &[&str]) -> String {
        fill(self.tr(lang), values)
    }

    fn words(self) -> [&'static str; 8] {
        match self {
            Word::BoxesNotNumbers => [
                "the power and the feed of the boxes are not numbers",
                "la potencia y el avance de las casillas no son números",
                "Leistung und Vorschub der Felder sind keine Zahlen",
                "la puissance et l'avance des cases ne sont pas des nombres",
                "la potenza e l'avanzamento delle caselle non sono numeri",
                "入力欄の出力と送り速度が数値ではありません",
                "输入框中的功率和进给不是数字",
                "a potência e o avanço das caixas não são números",
            ],
            Word::NoSuchLayer => [
                "there is no such layer",
                "no existe esa capa",
                "diese Ebene gibt es nicht",
                "ce calque n'existe pas",
                "questo livello non esiste",
                "そのレイヤーはありません",
                "没有这个图层",
                "essa camada não existe",
            ],
            Word::PowerPercentNotNumber => [
                "the power percent '{0}' is not a number",
                "el porcentaje de potencia '{0}' no es un número",
                "der Leistungsprozentwert '{0}' ist keine Zahl",
                "le pourcentage de puissance '{0}' n'est pas un nombre",
                "la percentuale di potenza '{0}' non è un numero",
                "出力の割合 '{0}' は数値ではありません",
                "功率百分比 '{0}' 不是数字",
                "a percentagem de potência '{0}' não é um número",
            ],
            Word::SpeedPercentNotNumber => [
                "the speed percent '{0}' is not a number",
                "el porcentaje de velocidad '{0}' no es un número",
                "der Geschwindigkeitsprozentwert '{0}' ist keine Zahl",
                "le pourcentage de vitesse '{0}' n'est pas un nombre",
                "la percentuale di velocità '{0}' non è un numero",
                "速度の割合 '{0}' は数値ではありません",
                "速度百分比 '{0}' 不是数字",
                "a percentagem de velocidade '{0}' não é um número",
            ],
            Word::AdjustAsked => [
                "asked the server for {0} % of the power and {1} % of the speed of the job that runs",
                "se ha pedido al servidor el {0} % de la potencia y el {1} % de la velocidad del trabajo en marcha",
                "beim Server {0} % der Leistung und {1} % der Geschwindigkeit des laufenden Auftrags angefragt",
                "demandé au serveur {0} % de la puissance et {1} % de la vitesse du travail en cours",
                "chiesto al server il {0} % della potenza e il {1} % della velocità del lavoro in corso",
                "実行中のジョブの出力 {0} %、速度 {1} % をサーバーに要求しました",
                "已向服务器请求运行中任务的功率 {0} %、速度 {1} %",
                "pediu-se ao servidor {0} % da potência e {1} % da velocidade do trabalho em curso",
            ],
            Word::AdjustPut => [
                "the server put the power at {0} % and the speed at {1} % of the plan (they were {2} % and {3} %), applied to {4}",
                "el servidor ha puesto la potencia al {0} % y la velocidad al {1} % del plan (estaban al {2} % y {3} %), aplicado a {4}",
                "der Server hat die Leistung auf {0} % und die Geschwindigkeit auf {1} % des Plans gesetzt (vorher {2} % und {3} %), angewendet auf {4}",
                "le serveur a mis la puissance à {0} % et la vitesse à {1} % du plan (elles étaient à {2} % et {3} %), appliqué à {4}",
                "il server ha messo la potenza al {0} % e la velocità al {1} % del piano (erano al {2} % e {3} %), applicato a {4}",
                "サーバーは出力を計画の {0} %、速度を {1} % に設定しました（以前は {2} % と {3} %）。適用先: {4}",
                "服务器已将功率设为计划的 {0} %、速度设为 {1} %（原为 {2} % 和 {3} %），应用于 {4}",
                "o servidor pôs a potência a {0} % e a velocidade a {1} % do plano (estavam a {2} % e {3} %), aplicado a {4}",
            ],
            Word::ProgramNotKnown => [
                "this window did not send the job that runs, so its power and speed are not known: only a lower power can be asked",
                "esta ventana no envió el trabajo en marcha y no conoce su potencia ni su velocidad: solo se puede pedir menos potencia",
                "dieses Fenster hat den laufenden Auftrag nicht gesendet und kennt Leistung und Geschwindigkeit nicht: nur eine niedrigere Leistung ist möglich",
                "cette fenêtre n'a pas envoyé le travail en cours et ne connaît ni sa puissance ni sa vitesse : seule une puissance plus faible peut être demandée",
                "questa finestra non ha inviato il lavoro in corso e non ne conosce potenza e velocità: si può chiedere solo meno potenza",
                "実行中のジョブはこのウィンドウから送信していないため、出力と速度が分かりません。出力を下げることだけ要求できます",
                "运行中的任务不是由本窗口发送的，无法得知其功率和速度：只能请求降低功率",
                "esta janela não enviou o trabalho em curso e não conhece a potência nem a velocidade: só se pode pedir menos potência",
            ],
            Word::JournalNotNamed => [
                "the file of the journal is not named",
                "no se ha dado el nombre del fichero del diario",
                "die Datei des Protokolls ist nicht benannt",
                "le fichier du journal n'est pas nommé",
                "il file del registro non è indicato",
                "記録ファイルの名前がありません",
                "未指定日志文件名",
                "não foi dado o nome do ficheiro do diário",
            ],
            Word::NoProgram => [
                "there is no program yet: work it out first",
                "todavía no hay programa: calcúlelo antes",
                "es gibt noch kein Programm: berechnen Sie es zuerst",
                "il n'y a pas encore de programme : calculez-le d'abord",
                "non c'è ancora un programma: calcolarlo prima",
                "まだプログラムがありません。先に計算してください",
                "还没有程序：请先计算",
                "ainda não há programa: calcule-o primeiro",
            ],
            Word::ProgramStale => [
                "the program is not the one of the boxes any more: work it out again",
                "el programa ya no corresponde a las casillas: calcúlelo de nuevo",
                "das Programm passt nicht mehr zu den Feldern: erneut berechnen",
                "le programme ne correspond plus aux cases : calculez-le à nouveau",
                "il programma non corrisponde più alle caselle: calcolarlo di nuovo",
                "プログラムは入力欄の内容と一致しません。もう一度計算してください",
                "程序与输入框不再一致：请重新计算",
                "o programa já não corresponde às caixas: calcule-o de novo",
            ],
            Word::JournalIsSettings => [
                "{0}: it is the file of settings; the journal is kept in a file of its own",
                "{0}: es el fichero de ajustes; el diario va en un fichero propio",
                "{0}: das ist die Einstellungsdatei; das Protokoll hat eine eigene Datei",
                "{0} : c'est le fichier de réglages ; le journal a son propre fichier",
                "{0}: è il file delle impostazioni; il registro sta in un file a parte",
                "{0}: 設定ファイルです。記録は専用のファイルに保存します",
                "{0}：这是设置文件；日志保存在单独的文件中",
                "{0}: é o ficheiro de definições; o diário fica num ficheiro próprio",
            ],
            Word::CheckNotMade => [
                "the check of the program could not be made",
                "no se ha podido comprobar el programa",
                "das Programm konnte nicht geprüft werden",
                "le programme n'a pas pu être vérifié",
                "non è stato possibile verificare il programma",
                "プログラムを検査できませんでした",
                "无法检查程序",
                "não foi possível verificar o programa",
            ],
            Word::Clock => [
                "the clock of the computer is before 1970",
                "el reloj del ordenador está antes de 1970",
                "die Uhr des Rechners steht vor 1970",
                "l'horloge de l'ordinateur est antérieure à 1970",
                "l'orologio del computer è precedente al 1970",
                "コンピューターの時計が1970年より前になっています",
                "计算机时钟早于1970年",
                "o relógio do computador está antes de 1970",
            ],
            Word::NotedPass => [
                "noted: the program passed the check",
                "anotado: el programa superó la comprobación",
                "notiert: das Programm hat die Prüfung bestanden",
                "noté : le programme a passé la vérification",
                "annotato: il programma ha superato la verifica",
                "記録しました。プログラムは検査に合格しました",
                "已记录：程序通过检查",
                "anotado: o programa passou na verificação",
            ],
            Word::NotedFail => [
                "noted: the program FAILED the check",
                "anotado: el programa NO superó la comprobación",
                "notiert: das Programm hat die Prüfung NICHT bestanden",
                "noté : le programme a ÉCHOUÉ à la vérification",
                "annotato: il programma NON ha superato la verifica",
                "記録しました。プログラムは検査に不合格です",
                "已记录：程序未通过检查",
                "anotado: o programa FALHOU na verificação",
            ],
            Word::NoDrawing => [
                "there is no drawing open to lay out",
                "no hay ningún dibujo abierto para repartir",
                "es ist keine Zeichnung zum Anordnen geöffnet",
                "aucun dessin ouvert à répartir",
                "non c'è nessun disegno aperto da disporre",
                "配置する図面が開かれていません",
                "没有打开可排版的图纸",
                "não há nenhum desenho aberto para dispor",
            ],
            Word::OutNotNamed => [
                "the file to write is not named",
                "no se ha dado el nombre del fichero a escribir",
                "die zu schreibende Datei ist nicht benannt",
                "le fichier à écrire n'est pas nommé",
                "il file da scrivere non è indicato",
                "書き込むファイルの名前がありません",
                "未指定要写入的文件名",
                "não foi dado o nome do ficheiro a escrever",
            ],
            Word::OutExtension => [
                "{0}: the file to write must end in .svg or .dxf",
                "{0}: el fichero a escribir debe acabar en .svg o .dxf",
                "{0}: die zu schreibende Datei muss auf .svg oder .dxf enden",
                "{0} : le fichier à écrire doit finir par .svg ou .dxf",
                "{0}: il file da scrivere deve finire in .svg o .dxf",
                "{0}: 書き込むファイルは .svg か .dxf で終わる必要があります",
                "{0}：要写入的文件必须以 .svg 或 .dxf 结尾",
                "{0}: o ficheiro a escrever tem de terminar em .svg ou .dxf",
            ],
            Word::OutIsDrawing => [
                "{0} is the drawing that is open: it is never written over",
                "{0} es el dibujo abierto: nunca se sobrescribe",
                "{0} ist die geöffnete Zeichnung: sie wird nie überschrieben",
                "{0} est le dessin ouvert : il n'est jamais écrasé",
                "{0} è il disegno aperto: non viene mai sovrascritto",
                "{0} は開いている図面です。上書きすることはありません",
                "{0} 是当前打开的图纸：绝不会被覆盖",
                "{0} é o desenho aberto: nunca é substituído",
            ],
            Word::IsSettings => [
                "{0}: it is the file of settings",
                "{0}: es el fichero de ajustes",
                "{0}: das ist die Einstellungsdatei",
                "{0} : c'est le fichier de réglages",
                "{0}: è il file delle impostazioni",
                "{0}: 設定ファイルです",
                "{0}：这是设置文件",
                "{0}: é o ficheiro de definições",
            ],
            Word::KeepsOwnData => [
                "{0}: the program keeps its own data there",
                "{0}: el programa guarda ahí sus propios datos",
                "{0}: dort speichert das Programm eigene Daten",
                "{0} : le programme y garde ses propres données",
                "{0}: il programma vi conserva i propri dati",
                "{0}: プログラム自身のデータが保存されています",
                "{0}：程序在此保存自身数据",
                "{0}: o programa guarda aí os seus próprios dados",
            ],
            Word::NestDone => [
                "{0} parts ({1} turned) laid out on a sheet of {2} x {3} mm, using {4} x {5} mm; the boxes of the parts cover {6} % of the sheet; written to {7} as {8}",
                "{0} piezas ({1} giradas) repartidas en una plancha de {2} x {3} mm, ocupando {4} x {5} mm; las cajas de las piezas cubren el {6} % de la plancha; escrito en {7} como {8}",
                "{0} Teile ({1} gedreht) auf einer Platte von {2} x {3} mm angeordnet, belegt {4} x {5} mm; die Rahmen der Teile bedecken {6} % der Platte; geschrieben nach {7} als {8}",
                "{0} pièces ({1} tournées) réparties sur une plaque de {2} x {3} mm, occupant {4} x {5} mm ; les cadres des pièces couvrent {6} % de la plaque ; écrit dans {7} en {8}",
                "{0} pezzi ({1} ruotati) disposti su una lastra di {2} x {3} mm, occupando {4} x {5} mm; i riquadri dei pezzi coprono il {6} % della lastra; scritto in {7} come {8}",
                "{0} 個の部品（回転 {1} 個）を {2} x {3} mm の板に配置しました。使用範囲は {4} x {5} mm、部品の枠は板の {6} % です。{7} に {8} として書き込みました",
                "已将 {0} 个零件（旋转 {1} 个）排在 {2} x {3} mm 的板材上，占用 {4} x {5} mm；零件外框覆盖板材的 {6} %；已写入 {7}（{8}）",
                "{0} peças ({1} rodadas) dispostas numa chapa de {2} x {3} mm, ocupando {4} x {5} mm; as caixas das peças cobrem {6} % da chapa; escrito em {7} como {8}",
            ],
            Word::NestInHoles => [
                "; {0} part(s) put into holes",
                "; {0} pieza(s) metidas en agujeros",
                "; {0} Teil(e) in Löcher gesetzt",
                " ; {0} pièce(s) placée(s) dans des trous",
                "; {0} pezzo/i messi nei fori",
                "。穴の中に配置した部品: {0}",
                "；{0} 个零件放入孔内",
                "; {0} peça(s) colocada(s) em furos",
            ],
            Word::SheetLargerThanBed => [
                "; the sheet is larger than the bed of the settings",
                "; la plancha es más grande que la cama de los ajustes",
                "; die Platte ist größer als das Bett der Einstellungen",
                " ; la plaque est plus grande que le plateau des réglages",
                "; la lastra è più grande del piano delle impostazioni",
                "。板は設定のベッドより大きいです",
                "；板材大于设置中的加工台面",
                "; a chapa é maior do que a mesa das definições",
            ],
            Word::NothingLaidOut => [
                "nothing was laid out yet",
                "todavía no se ha repartido nada",
                "es wurde noch nichts angeordnet",
                "rien n'a encore été réparti",
                "non è stato ancora disposto nulla",
                "まだ何も配置していません",
                "尚未进行排版",
                "ainda não se dispôs nada",
            ],
            Word::Opened => [
                "{0}: opened",
                "{0}: abierto",
                "{0}: geöffnet",
                "{0} : ouvert",
                "{0}: aperto",
                "{0}: 開きました",
                "{0}：已打开",
                "{0}: aberto",
            ],
            Word::NotOpened => [
                "{0}: it could not be opened",
                "{0}: no se ha podido abrir",
                "{0}: konnte nicht geöffnet werden",
                "{0} : impossible à ouvrir",
                "{0}: non è stato possibile aprirlo",
                "{0}: 開けませんでした",
                "{0}：无法打开",
                "{0}: não foi possível abrir",
            ],
            Word::NumberBad => [
                "{0} is '{1}': it must be a number",
                "{0} es '{1}': debe ser un número",
                "{0} ist '{1}': es muss eine Zahl sein",
                "{0} vaut '{1}' : ce doit être un nombre",
                "{0} è '{1}': deve essere un numero",
                "{0}が '{1}' です。数値を入力してください",
                "{0}为 '{1}'：必须是数字",
                "{0} é '{1}': tem de ser um número",
            ],
            Word::NumberNotFinite => [
                "{0} must be a finite number",
                "{0} debe ser un número finito",
                "{0} muss eine endliche Zahl sein",
                "{0} doit être un nombre fini",
                "{0} deve essere un numero finito",
                "{0}は有限の数値にしてください",
                "{0}必须是有限的数字",
                "{0} tem de ser um número finito",
            ],
            Word::SheetWidth => [
                "the width of the sheet",
                "el ancho de la plancha",
                "die Breite der Platte",
                "la largeur de la plaque",
                "la larghezza della lastra",
                "板の幅",
                "板材宽度",
                "a largura da chapa",
            ],
            Word::SheetHeight => [
                "the height of the sheet",
                "el alto de la plancha",
                "die Höhe der Platte",
                "la hauteur de la plaque",
                "l'altezza della lastra",
                "板の高さ",
                "板材高度",
                "a altura da chapa",
            ],
            Word::Gap => [
                "the gap",
                "la separación",
                "der Abstand",
                "l'écart",
                "la distanza",
                "間隔",
                "间距",
                "a separação",
            ],
            Word::Margin => [
                "the margin",
                "el margen",
                "der Rand",
                "la marge",
                "il margine",
                "余白",
                "边距",
                "a margem",
            ],
            Word::NotText => [
                "{0}: not text",
                "{0}: no es texto",
                "{0}: kein Text",
                "{0} : ce n'est pas du texte",
                "{0}: non è testo",
                "{0}: テキストではありません",
                "{0}：不是文本",
                "{0}: não é texto",
            ],
            Word::BookNotOwn => [
                "{0}: the file is there and is not the book in use; it is not written over",
                "{0}: el fichero ya existe y no es el libro en uso; no se sobrescribe",
                "{0}: die Datei existiert und ist nicht das benutzte Buch; sie wird nicht überschrieben",
                "{0} : le fichier existe et n'est pas le livre en cours ; il n'est pas écrasé",
                "{0}: il file esiste e non è il libro in uso; non viene sovrascritto",
                "{0}: ファイルは存在し、使用中のブックではないため上書きしません",
                "{0}：文件已存在且不是正在使用的预设册；不会覆盖",
                "{0}: o ficheiro já existe e não é o livro em uso; não é substituído",
            ],
            Word::BookIsSettings => [
                "{0}: it is the file of settings; the book is kept in a file of its own",
                "{0}: es el fichero de ajustes; el libro va en un fichero propio",
                "{0}: das ist die Einstellungsdatei; das Buch hat eine eigene Datei",
                "{0} : c'est le fichier de réglages ; le livre a son propre fichier",
                "{0}: è il file delle impostazioni; il libro sta in un file a parte",
                "{0}: 設定ファイルです。ブックは専用のファイルに保存します",
                "{0}：这是设置文件；预设册保存在单独的文件中",
                "{0}: é o ficheiro de definições; o livro fica num ficheiro próprio",
            ],
            Word::NoLayerInTable => [
                "there is no layer in the table",
                "no hay ninguna capa en la tabla",
                "es steht keine Ebene in der Tabelle",
                "aucun calque dans la table",
                "nessun livello nella tabella",
                "表にレイヤーがありません",
                "表中没有图层",
                "não há nenhuma camada na tabela",
            ],
            Word::SkippedNoPreset => [
                "a layer that is skipped gives no preset",
                "una capa omitida no da ningún preajuste",
                "eine übersprungene Ebene ergibt keine Vorgabe",
                "un calque ignoré ne donne pas de préréglage",
                "un livello saltato non dà alcuna preimpostazione",
                "スキップするレイヤーからはプリセットを作れません",
                "跳过的图层不能生成预设",
                "uma camada ignorada não dá predefinição",
            ],
            Word::NoPresetChosen => [
                "there is no preset chosen",
                "no hay ningún preajuste elegido",
                "keine Vorgabe ausgewählt",
                "aucun préréglage choisi",
                "nessuna preimpostazione scelta",
                "プリセットが選ばれていません",
                "未选择预设",
                "não há nenhuma predefinição escolhida",
            ],
            Word::NotLinked => [
                "the layer is not linked",
                "la capa no está enlazada",
                "die Ebene ist nicht verknüpft",
                "le calque n'est pas lié",
                "il livello non è collegato",
                "レイヤーはリンクされていません",
                "该图层未链接",
                "a camada não está ligada",
            ],
            Word::PowerNotNumber => [
                "the power '{0}' is not a number",
                "la potencia '{0}' no es un número",
                "die Leistung '{0}' ist keine Zahl",
                "la puissance '{0}' n'est pas un nombre",
                "la potenza '{0}' non è un numero",
                "出力 '{0}' は数値ではありません",
                "功率 '{0}' 不是数字",
                "a potência '{0}' não é um número",
            ],
            Word::SpeedNotNumber => [
                "the speed '{0}' is not a number",
                "la velocidad '{0}' no es un número",
                "die Geschwindigkeit '{0}' ist keine Zahl",
                "la vitesse '{0}' n'est pas un nombre",
                "la velocità '{0}' non è un numero",
                "速度 '{0}' は数値ではありません",
                "速度 '{0}' 不是数字",
                "a velocidade '{0}' não é um número",
            ],
            Word::PassesNotWhole => [
                "the passes '{0}' is not a whole number",
                "las pasadas '{0}' no son un número entero",
                "die Durchgänge '{0}' sind keine ganze Zahl",
                "les passes '{0}' ne sont pas un nombre entier",
                "le passate '{0}' non sono un numero intero",
                "パス回数 '{0}' は整数ではありません",
                "遍数 '{0}' 不是整数",
                "as passagens '{0}' não são um número inteiro",
            ],
            Word::NotCompared => [
                "the program could not be compared with the controller: check the boxes of the limits",
                "no se ha podido comparar el programa con el controlador: revise las casillas de los límites",
                "das Programm konnte nicht mit der Steuerung verglichen werden: prüfen Sie die Grenzwertfelder",
                "le programme n'a pas pu être comparé au contrôleur : vérifiez les cases des limites",
                "non è stato possibile confrontare il programma con il controllore: controllare le caselle dei limiti",
                "プログラムをコントローラーと比較できませんでした。上限の入力欄を確認してください",
                "无法将程序与控制器比较：请检查限值输入框",
                "não foi possível comparar o programa com o controlador: verifique as caixas dos limites",
            ],
            Word::OpenDrawingFirst => [
                "open a drawing first",
                "abra antes un dibujo",
                "zuerst eine Zeichnung öffnen",
                "ouvrez d'abord un dessin",
                "aprire prima un disegno",
                "先に図面を開いてください",
                "请先打开图纸",
                "abra primeiro um desenho",
            ],
            Word::SublayerThere => [
                "sublayer {0}/{1} is there already",
                "la subcapa {0}/{1} ya existe",
                "die Unterebene {0}/{1} gibt es schon",
                "le sous-calque {0}/{1} existe déjà",
                "il sottolivello {0}/{1} esiste già",
                "サブレイヤー {0}/{1} はすでにあります",
                "子图层 {0}/{1} 已存在",
                "a subcamada {0}/{1} já existe",
            ],
            Word::TooManySublayers => [
                "layer {0}: more than {1} sub-layers",
                "capa {0}: más de {1} subcapas",
                "Ebene {0}: mehr als {1} Unterebenen",
                "calque {0} : plus de {1} sous-calques",
                "livello {0}: più di {1} sottolivelli",
                "レイヤー {0}: サブレイヤーが {1} 個を超えています",
                "图层 {0}：子图层超过 {1} 个",
                "camada {0}: mais de {1} subcamadas",
            ],
            Word::NameMaterial => [
                "type the name of the material or choose one",
                "escriba el nombre del material o elija uno",
                "geben Sie den Namen des Materials ein oder wählen Sie eines",
                "saisissez le nom du matériau ou choisissez-en un",
                "scrivere il nome del materiale o sceglierne uno",
                "材料名を入力するか選んでください",
                "请输入材料名称或选择一种",
                "escreva o nome do material ou escolha um",
            ],
            Word::StripsEmpty => [
                "the number of strips is empty",
                "el número de tiras está vacío",
                "die Anzahl der Streifen ist leer",
                "le nombre de bandes est vide",
                "il numero di strisce è vuoto",
                "帯の本数が空欄です",
                "条带数量为空",
                "o número de tiras está vazio",
            ],
            Word::ServerNeeded => [
                "server_address and server_machine are needed: give them in [server] of the settings file",
                "hacen falta server_address y server_machine: indíquelos en [server] del fichero de ajustes",
                "server_address und server_machine werden gebraucht: in [server] der Einstellungsdatei angeben",
                "server_address et server_machine sont nécessaires : indiquez-les dans [server] du fichier de réglages",
                "servono server_address e server_machine: indicarli in [server] del file delle impostazioni",
                "server_address と server_machine が必要です。設定ファイルの [server] に指定してください",
                "需要 server_address 和 server_machine：请在设置文件的 [server] 中填写",
                "são necessários server_address e server_machine: indique-os em [server] do ficheiro de definições",
            ],
            Word::TokenEmpty => [
                "server_token is empty: give it in [server] of the settings file or in the variable {0}, or log in with the panel of the server",
                "server_token está vacío: indíquelo en [server] del fichero de ajustes o en la variable {0}, o inicie sesión en el panel del servidor",
                "server_token ist leer: in [server] der Einstellungsdatei oder in der Variable {0} angeben, oder im Server-Panel anmelden",
                "server_token est vide : indiquez-le dans [server] du fichier de réglages ou dans la variable {0}, ou connectez-vous dans le panneau du serveur",
                "server_token è vuoto: indicarlo in [server] del file delle impostazioni o nella variabile {0}, oppure accedere dal pannello del server",
                "server_token が空です。設定ファイルの [server] か変数 {0} に指定するか、サーバーのパネルでログインしてください",
                "server_token 为空：请在设置文件的 [server] 或变量 {0} 中填写，或在服务器面板中登录",
                "server_token está vazio: indique-o em [server] do ficheiro de definições ou na variável {0}, ou inicie sessão no painel do servidor",
            ],
            Word::ProgramChanged => [
                "the program changed after the server asked: send it again",
                "el programa cambió después de que el servidor preguntara: envíelo de nuevo",
                "das Programm hat sich nach der Rückfrage des Servers geändert: erneut senden",
                "le programme a changé après la demande du serveur : envoyez-le à nouveau",
                "il programma è cambiato dopo la richiesta del server: inviarlo di nuovo",
                "サーバーの確認後にプログラムが変わりました。もう一度送信してください",
                "服务器询问之后程序已更改：请重新发送",
                "o programa mudou depois de o servidor perguntar: envie-o de novo",
            ],
            Word::Hazard => [
                "DANGER: '{0}' reads like a material that must never be put under a laser ({1}). {2}",
                "PELIGRO: '{0}' parece un material que nunca debe ponerse bajo un láser ({1}). {2}",
                "GEFAHR: '{0}' klingt nach einem Material, das nie unter einen Laser darf ({1}). {2}",
                "DANGER : '{0}' ressemble à un matériau qui ne doit jamais passer sous un laser ({1}). {2}",
                "PERICOLO: '{0}' sembra un materiale che non va mai messo sotto un laser ({1}). {2}",
                "危険: '{0}' はレーザーにかけてはならない材料と思われます（{1}）。{2}",
                "危险：'{0}' 似乎是绝不能用激光加工的材料（{1}）。{2}",
                "PERIGO: '{0}' parece um material que nunca deve ser posto sob um laser ({1}). {2}",
            ],
            Word::NotNumberAt => [
                "{0}: '{1}' is not a number",
                "{0}: '{1}' no es un número",
                "{0}: '{1}' ist keine Zahl",
                "{0} : '{1}' n'est pas un nombre",
                "{0}: '{1}' non è un numero",
                "{0}: '{1}' は数値ではありません",
                "{0}：'{1}' 不是数字",
                "{0}: '{1}' não é um número",
            ],
            Word::NotWholeAt => [
                "{0}: {1} is not a whole number from 1 up",
                "{0}: {1} no es un número entero desde 1",
                "{0}: {1} ist keine ganze Zahl ab 1",
                "{0} : {1} n'est pas un nombre entier à partir de 1",
                "{0}: {1} non è un numero intero da 1 in su",
                "{0}: {1} は 1 以上の整数ではありません",
                "{0}：{1} 不是从 1 起的整数",
                "{0}: {1} não é um número inteiro a partir de 1",
            ],
            Word::BoxEmptyAt => [
                "{0}: a box is empty",
                "{0}: hay una casilla vacía",
                "{0}: ein Feld ist leer",
                "{0} : une case est vide",
                "{0}: una casella è vuota",
                "{0}: 空欄があります",
                "{0}：有一个框为空",
                "{0}: há uma caixa vazia",
            ],
            Word::NoMaterialNamed => [
                "there is no material '{0}'",
                "no existe el material '{0}'",
                "es gibt kein Material '{0}'",
                "il n'y a pas de matériau '{0}'",
                "non esiste il materiale '{0}'",
                "材料 '{0}' はありません",
                "没有材料 '{0}'",
                "não existe o material '{0}'",
            ],
            Word::NoMaterialEdited => [
                "there is no material being edited",
                "no se está editando ningún material",
                "es wird kein Material bearbeitet",
                "aucun matériau n'est en cours de modification",
                "nessun materiale è in modifica",
                "編集中の材料はありません",
                "当前没有正在编辑的材料",
                "não está a ser editado nenhum material",
            ],
            Word::BurnsNothing => [
                "the work burns nothing",
                "el trabajo no quema nada",
                "die Arbeit brennt nichts",
                "le travail ne brûle rien",
                "il lavoro non brucia nulla",
                "この作業では何も焼きません",
                "该作业没有任何烧蚀",
                "o trabalho não queima nada",
            ],
            Word::LimitsInvalid => [
                "the limits of the boxes are not valid",
                "los límites de las casillas no son válidos",
                "die Grenzen der Felder sind nicht gültig",
                "les limites des cases ne sont pas valides",
                "i limiti delle caselle non sono validi",
                "入力欄の制限値が正しくありません",
                "输入框中的限值无效",
                "os limites das caixas não são válidos",
            ],
        }
    }
}

/// The names a refusal of a limit gives to what was refused, in the order of [`Lang::ALL`].
const REFUSED_NAMES: [[&str; 8]; 21] = [
    [
        "the power",
        "la potencia",
        "die Leistung",
        "la puissance",
        "la potenza",
        "出力",
        "功率",
        "a potência",
    ],
    [
        "the speed",
        "la velocidad",
        "die Geschwindigkeit",
        "la vitesse",
        "la velocità",
        "速度",
        "速度",
        "a velocidade",
    ],
    [
        "the power of the material",
        "la potencia del material",
        "die Leistung des Materials",
        "la puissance du matériau",
        "la potenza del materiale",
        "材料の出力",
        "材料的功率",
        "a potência do material",
    ],
    [
        "the speed of the material",
        "la velocidad del material",
        "die Geschwindigkeit des Materials",
        "la vitesse du matériau",
        "la velocità del materiale",
        "材料の速度",
        "材料的速度",
        "a velocidade do material",
    ],
    [
        "a power of the grid",
        "una potencia de la rejilla",
        "eine Leistung des Rasters",
        "une puissance de la grille",
        "una potenza della griglia",
        "格子の出力の一つ",
        "网格中的一个功率",
        "uma potência da grelha",
    ],
    [
        "a speed of the grid",
        "una velocidad de la rejilla",
        "eine Geschwindigkeit des Rasters",
        "une vitesse de la grille",
        "una velocità della griglia",
        "格子の速度の一つ",
        "网格中的一个速度",
        "uma velocidade da grelha",
    ],
    [
        "the power of the frame",
        "la potencia del marco",
        "die Leistung des Rahmens",
        "la puissance du cadre",
        "la potenza della cornice",
        "枠の出力",
        "边框的功率",
        "a potência da moldura",
    ],
    [
        "the speed of the frame",
        "la velocidad del marco",
        "die Geschwindigkeit des Rahmens",
        "la vitesse du cadre",
        "la velocità della cornice",
        "枠の速度",
        "边框的速度",
        "a velocidade da moldura",
    ],
    [
        "the power of the focus test",
        "la potencia de la prueba de enfoque",
        "die Leistung des Fokustests",
        "la puissance du test de mise au point",
        "la potenza della prova di fuoco",
        "焦点テストの出力",
        "对焦测试的功率",
        "a potência do teste de foco",
    ],
    [
        "the speed of the focus test",
        "la velocidad de la prueba de enfoque",
        "die Geschwindigkeit des Fokustests",
        "la vitesse du test de mise au point",
        "la velocità della prova di fuoco",
        "焦点テストの速度",
        "对焦测试的速度",
        "a velocidade do teste de foco",
    ],
    [
        "a power of the focus grid",
        "una potencia de la rejilla de enfoque",
        "eine Leistung des Fokusrasters",
        "une puissance de la grille de mise au point",
        "una potenza della griglia di fuoco",
        "焦点格子の出力の一つ",
        "对焦网格中的一个功率",
        "uma potência da grelha de foco",
    ],
    [
        "the power of the text",
        "la potencia del texto",
        "die Leistung des Textes",
        "la puissance du texte",
        "la potenza del testo",
        "文字の出力",
        "文字的功率",
        "a potência do texto",
    ],
    [
        "the speed of the text",
        "la velocidad del texto",
        "die Geschwindigkeit des Textes",
        "la vitesse du texte",
        "la velocità del testo",
        "文字の速度",
        "文字的速度",
        "a velocidade do texto",
    ],
    [
        "the power of the QR code",
        "la potencia del código QR",
        "die Leistung des QR-Codes",
        "la puissance du code QR",
        "la potenza del codice QR",
        "QRコードの出力",
        "二维码的功率",
        "a potência do código QR",
    ],
    [
        "the speed of the QR code",
        "la velocidad del código QR",
        "die Geschwindigkeit des QR-Codes",
        "la vitesse du code QR",
        "la velocità del codice QR",
        "QRコードの速度",
        "二维码的速度",
        "a velocidade do código QR",
    ],
    [
        "the power of the barcode",
        "la potencia del código de barras",
        "die Leistung des Strichcodes",
        "la puissance du code-barres",
        "la potenza del codice a barre",
        "バーコードの出力",
        "条形码的功率",
        "a potência do código de barras",
    ],
    [
        "the speed of the barcode",
        "la velocidad del código de barras",
        "die Geschwindigkeit des Strichcodes",
        "la vitesse du code-barres",
        "la velocità del codice a barre",
        "バーコードの速度",
        "条形码的速度",
        "a velocidade do código de barras",
    ],
    [
        "the power of the marks",
        "la potencia de las marcas",
        "die Leistung der Marken",
        "la puissance des repères",
        "la potenza dei segni",
        "マークの出力",
        "标记的功率",
        "a potência das marcas",
    ],
    [
        "the speed of the marks",
        "la velocidad de las marcas",
        "die Geschwindigkeit der Marken",
        "la vitesse des repères",
        "la velocità dei segni",
        "マークの速度",
        "标记的速度",
        "a velocidade das marcas",
    ],
    [
        "power",
        "potencia",
        "Leistung",
        "puissance",
        "potenza",
        "出力",
        "功率",
        "potência",
    ],
    [
        "speed",
        "velocidad",
        "Geschwindigkeit",
        "vitesse",
        "velocità",
        "速度",
        "速度",
        "velocidade",
    ],
];

/// The refusals of the window that are made in English further down, each with its places.
const REFUSALS: [[&str; 8]; 13] = [
    ["{0} is {1} mm/min: it is more than the limit of speed, max_speed_mm_min, which is {2} mm/min", "{0} es {1} mm/min: supera el límite de velocidad, max_speed_mm_min, que es {2} mm/min", "{0} ist {1} mm/min: das ist mehr als die Geschwindigkeitsgrenze max_speed_mm_min, die {2} mm/min beträgt", "{0} vaut {1} mm/min : c'est plus que la limite de vitesse, max_speed_mm_min, qui est de {2} mm/min", "{0} è {1} mm/min: supera il limite di velocità, max_speed_mm_min, che è {2} mm/min", "{0}は {1} mm/min です: 速度の上限 max_speed_mm_min ({2} mm/min) を超えています", "{0}为 {1} mm/min：超过了速度上限 max_speed_mm_min（{2} mm/min）", "{0} é {1} mm/min: ultrapassa o limite de velocidade, max_speed_mm_min, que é {2} mm/min"],
    ["{0} is {1} %: it is more than the limit of power, max_power_percent, which is {2} %", "{0} es {1} %: supera el límite de potencia, max_power_percent, que es {2} %", "{0} ist {1} %: das ist mehr als die Leistungsgrenze max_power_percent, die {2} % beträgt", "{0} vaut {1} % : c'est plus que la limite de puissance, max_power_percent, qui est de {2} %", "{0} è {1} %: supera il limite di potenza, max_power_percent, che è {2} %", "{0}は {1} % です: 出力の上限 max_power_percent ({2} %) を超えています", "{0}为 {1} %：超过了功率上限 max_power_percent（{2} %）", "{0} é {1} %: ultrapassa o limite de potência, max_power_percent, que é {2} %"],
    ["the power of the frame is {0} %: it must be {1} % or less (max_pilot_percent of [frame])", "la potencia del marco es {0} %: debe ser {1} % o menos (max_pilot_percent de [frame])", "die Leistung des Rahmens ist {0} %: sie darf höchstens {1} % sein (max_pilot_percent in [frame])", "la puissance du cadre vaut {0} % : elle doit être de {1} % au plus (max_pilot_percent de [frame])", "la potenza della cornice è {0} %: deve essere al massimo {1} % (max_pilot_percent di [frame])", "枠の出力は {0} % です: {1} % 以下にしてください ([frame] の max_pilot_percent)", "边框的功率为 {0} %：不得超过 {1} %（[frame] 的 max_pilot_percent）", "a potência da moldura é {0} %: tem de ser {1} % ou menos (max_pilot_percent de [frame])"],
    ["{0}: the file is larger than the window reads", "{0}: el fichero es más grande de lo que lee la ventana", "{0}: die Datei ist größer, als das Fenster liest", "{0} : le fichier est plus grand que ce que la fenêtre lit", "{0}: il file è più grande di quanto la finestra legga", "{0}: ファイルがウィンドウで読み込める大きさを超えています", "{0}：文件超过了窗口可读取的大小", "{0}: o ficheiro é maior do que a janela lê"],
    ["{0}: the file is larger than {1} bytes (max_file_bytes)", "{0}: el fichero supera los {1} bytes (max_file_bytes)", "{0}: die Datei ist größer als {1} Byte (max_file_bytes)", "{0} : le fichier dépasse {1} octets (max_file_bytes)", "{0}: il file supera i {1} byte (max_file_bytes)", "{0}: ファイルが {1} バイトを超えています (max_file_bytes)", "{0}：文件超过 {1} 字节（max_file_bytes）", "{0}: o ficheiro tem mais de {1} bytes (max_file_bytes)"],
    ["not a drawing this program reads (SVG, DXF, HP-GL, LBRN2)", "no es un dibujo que este programa lea (SVG, DXF, HP-GL, LBRN2)", "keine Zeichnung, die dieses Programm liest (SVG, DXF, HP-GL, LBRN2)", "ce n'est pas un dessin que ce programme lit (SVG, DXF, HP-GL, LBRN2)", "non è un disegno che questo programma legga (SVG, DXF, HP-GL, LBRN2)", "このプログラムが読める図面ではありません (SVG、DXF、HP-GL、LBRN2)", "不是本程序可读取的图纸（SVG、DXF、HP-GL、LBRN2）", "não é um desenho que este programa leia (SVG, DXF, HP-GL, LBRN2)"],
    ["the work has no move in the plane", "el trabajo no tiene ningún movimiento en el plano", "die Arbeit hat keine Bewegung in der Ebene", "le travail n'a aucun mouvement dans le plan", "il lavoro non ha alcun movimento nel piano", "この作業には平面上の移動がありません", "该作业在平面内没有任何移动", "o trabalho não tem nenhum movimento no plano"],
    ["{0}: the program has no move in the plane", "{0}: el programa no tiene ningún movimiento en el plano", "{0}: das Programm hat keine Bewegung in der Ebene", "{0} : le programme n'a aucun mouvement dans le plan", "{0}: il programma non ha alcun movimento nel piano", "{0}: このプログラムには平面上の移動がありません", "{0}：该程序在平面内没有任何移动", "{0}: o programa não tem nenhum movimento no plano"],
    ["the material {0} has no power", "el material {0} no tiene potencia", "das Material {0} hat keine Leistung", "le matériau {0} n'a pas de puissance", "il materiale {0} non ha una potenza", "材料 {0} には出力がありません", "材料 {0} 没有功率", "o material {0} não tem potência"],
    ["the material {0} has no speed", "el material {0} no tiene velocidad", "das Material {0} hat keine Geschwindigkeit", "le matériau {0} n'a pas de vitesse", "il materiale {0} non ha una velocità", "材料 {0} には速度がありません", "材料 {0} 没有速度", "o material {0} não tem velocidade"],
    ["the journal was not noted: {0}", "no se ha anotado el diario: {0}", "das Journal wurde nicht geschrieben: {0}", "le journal n'a pas été noté : {0}", "il diario non è stato annotato: {0}", "作業記録に書き込めませんでした: {0}", "未能记入日志：{0}", "o diário não foi anotado: {0}"],
    ["{0}: the file of the macros is too large", "{0}: el fichero de macros es demasiado grande", "{0}: die Makrodatei ist zu groß", "{0} : le fichier des macros est trop grand", "{0}: il file delle macro è troppo grande", "{0}: マクロのファイルが大きすぎます", "{0}：宏文件过大", "{0}: o ficheiro das macros é demasiado grande"],
    ["{0}: not a drawing this program reads (SVG, DXF, HP-GL, LBRN2)", "{0}: no es un dibujo que este programa lea (SVG, DXF, HP-GL, LBRN2)", "{0}: keine Zeichnung, die dieses Programm liest (SVG, DXF, HP-GL, LBRN2)", "{0} : ce n'est pas un dessin que ce programme lit (SVG, DXF, HP-GL, LBRN2)", "{0}: non è un disegno che questo programma legga (SVG, DXF, HP-GL, LBRN2)", "{0}: このプログラムが読める図面ではありません (SVG、DXF、HP-GL、LBRN2)", "{0}：不是本程序可读取的图纸（SVG、DXF、HP-GL、LBRN2）", "{0}: não é um desenho que este programa leia (SVG, DXF, HP-GL, LBRN2)"],
];

/// The values a note has in the places of an English sentence, `None` when the note is another one. The places are `{0}`, `{1}` and so on, in that order, and the note is read from its end,
/// so that a name or a path with the words of the sentence in it stays whole.
fn places<'a>(english: &str, note: &'a str) -> Option<Vec<&'a str>> {
    let mut literals = Vec::new();
    let mut rest = english;
    for k in 0.. {
        match rest.split_once(&format!("{{{k}}}")) {
            Some((before, after)) => {
                literals.push(before);
                rest = after;
            }
            None => break,
        }
    }
    let mut head = note.strip_suffix(rest)?;
    if literals.is_empty() {
        return head.is_empty().then(Vec::new);
    }
    let mut values = Vec::new();
    for between in literals[1..].iter().rev() {
        let (before, value) = head.rsplit_once(between)?;
        values.push(value);
        head = before;
    }
    values.push(head.strip_prefix(literals[0])?);
    values.reverse();
    Some(values)
}

/// What was refused by a limit in a language; where it comes from (`layer red: `) and a name that is not known (`--feed`) stay as they are.
fn refused_name(what: &str, lang: Lang) -> String {
    let (from, name) = match what.rsplit_once(": ") {
        Some((from, name)) => (Some(from), name),
        None => (None, what),
    };
    let said = REFUSED_NAMES
        .iter()
        .find(|n| n[0] == name)
        .map_or(name, |n| n[lang as usize]);
    match from {
        Some(from) => format!("{from}: {said}"),
        None => said.to_string(),
    }
}

/// A refusal of the window that was made in English, said in a language; any other note is left as it was written.
pub fn refusal(note: &str, lang: Lang) -> String {
    for (i, sentence) in REFUSALS.iter().enumerate() {
        let Some(values) = places(sentence[0], note) else {
            continue;
        };
        let mut values: Vec<String> = values.into_iter().map(str::to_string).collect();
        // the first two sentences begin with the name of what was refused
        if i < 2 {
            values[0] = refused_name(&values[0], lang);
        }
        let values: Vec<&str> = values.iter().map(String::as_str).collect();
        return fill(sentence[lang as usize], &values);
    }
    note.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_made_in_english_is_said_in_every_language_with_its_values() {
        for r in REFUSALS.iter().chain(REFUSED_NAMES.iter()) {
            for said in r {
                assert!(!said.trim().is_empty(), "{}", r[0]);
                for k in 0..4 {
                    let place = format!("{{{k}}}");
                    assert_eq!(said.contains(&place), r[0].contains(&place), "{said}");
                }
            }
        }
        let over = crate::safety::check_speed("layer red: speed", 9000.0, 3000.0).unwrap_err();
        assert_eq!(refusal(&over, Lang::En), over);
        assert_eq!(
            refusal(&over, Lang::Es),
            "layer red: velocidad es 9000 mm/min: supera el límite de velocidad, max_speed_mm_min, que es 3000 mm/min"
        );
        let over = crate::safety::check_power("the power", 80.0, 50.0).unwrap_err();
        assert!(refusal(&over, Lang::Pt).starts_with("a potência é 80 %"));
        assert_eq!(
            refusal(
                "a is b: c.svg: the file is larger than 10 bytes (max_file_bytes)",
                Lang::Es
            ),
            "a is b: c.svg: el fichero supera los 10 bytes (max_file_bytes)"
        );
        assert_eq!(refusal("something else", Lang::Ja), "something else");
    }

    #[test]
    fn every_answer_of_the_window_has_eight_sentences_with_the_same_places() {
        for (i, w) in Word::ALL.iter().enumerate() {
            assert!(!Word::ALL[i + 1..].contains(w), "{w:?} is listed twice");
            for l in Lang::ALL {
                assert!(!w.tr(l).trim().is_empty(), "{w:?} in {}", l.code());
                for k in 0..9 {
                    let place = format!("{{{k}}}");
                    assert_eq!(
                        w.tr(l).contains(&place),
                        w.tr(Lang::En).contains(&place),
                        "{w:?} in {}: {place}",
                        l.code()
                    );
                }
            }
        }
    }
}
