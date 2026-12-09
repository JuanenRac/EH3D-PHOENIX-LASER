// =============================================================================
// EH3D-PHOENIX-LASER - src/objwords.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
// EH3D-PHOENIX-LASER - the words of the codes of the objects.
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D). GPL-3.0-or-later.
//! What each code of `objects` (`PHOENIX-LASER-OBJ-...`) means, in the eight languages. The code is the stable part: it is never translated. A message in a language other than English
//! keeps the code, says what it means and keeps the English detail (the object, the numbers) in brackets.

use crate::lang::Lang;
use crate::objects::CODES;

/// The sentences, one row for each code of [`CODES`] in the same order, each in the order of [`Lang::ALL`] (English, Spanish, German, French, Italian, Japanese, Chinese, Portuguese).
const WORDS: [[&str; 8]; CODES.len()] = [
    [
        "the file of objects is too large",
        "el fichero de objetos es demasiado grande",
        "die Objektdatei ist zu groß",
        "le fichier des objets est trop grand",
        "il file degli oggetti è troppo grande",
        "オブジェクトファイルが大きすぎます",
        "对象文件过大",
        "o ficheiro de objetos é demasiado grande",
    ],
    [
        "a line or a section is not written as it should be",
        "una línea o una sección no está bien escrita",
        "eine Zeile oder ein Abschnitt ist nicht richtig geschrieben",
        "une ligne ou une section est mal écrite",
        "una riga o una sezione non è scritta correttamente",
        "行またはセクションの書き方が正しくありません",
        "某一行或某一节的写法不正确",
        "uma linha ou uma secção não está bem escrita",
    ],
    [
        "the identity of an object is not valid",
        "la identidad de un objeto no es válida",
        "die Kennung eines Objekts ist ungültig",
        "l'identifiant d'un objet n'est pas valable",
        "l'identità di un oggetto non è valida",
        "オブジェクトの識別子が無効です",
        "对象标识无效",
        "a identidade de um objeto não é válida",
    ],
    [
        "a setting is not one of an override, or is given twice",
        "un ajuste no es de los de un objeto, o está repetido",
        "eine Einstellung gibt es für Objekte nicht oder sie ist doppelt angegeben",
        "un réglage n'existe pas pour un objet, ou il est donné deux fois",
        "un'impostazione non è di un oggetto, o è data due volte",
        "オブジェクトにない設定か、同じ設定が二回指定されています",
        "对象没有该设置项，或该项重复给出",
        "uma definição não é das de um objeto, ou está repetida",
    ],
    [
        "a value is not valid or is out of its range",
        "un valor no es válido o está fuera de su intervalo",
        "ein Wert ist ungültig oder außerhalb seines Bereichs",
        "une valeur n'est pas valable ou sort de sa plage",
        "un valore non è valido o è fuori dal suo intervallo",
        "値が無効か、範囲外です",
        "某个值无效或超出范围",
        "um valor não é válido ou está fora do seu intervalo",
    ],
    [
        "the same object is described twice",
        "el mismo objeto está descrito dos veces",
        "dasselbe Objekt ist zweimal beschrieben",
        "le même objet est décrit deux fois",
        "lo stesso oggetto è descritto due volte",
        "同じオブジェクトが二回記述されています",
        "同一对象被描述了两次",
        "o mesmo objeto está descrito duas vezes",
    ],
    [
        "there are more overrides than allowed",
        "hay más objetos con ajustes propios de los permitidos",
        "es gibt mehr Objekteinstellungen als erlaubt",
        "il y a plus de réglages d'objets que permis",
        "ci sono più impostazioni di oggetti del consentito",
        "オブジェクト別の設定が上限を超えています",
        "对象单独设置的数量超过上限",
        "há mais objetos com definições próprias do que o permitido",
    ],
    [
        "an object says nothing to change",
        "un objeto no indica nada que cambiar",
        "ein Objekt gibt nichts zu ändern an",
        "un objet n'indique rien à changer",
        "un oggetto non indica nulla da cambiare",
        "オブジェクトに変更内容がありません",
        "某个对象没有任何要更改的内容",
        "um objeto não indica nada para alterar",
    ],
    [
        "the drawing has no object with that identity",
        "el dibujo no tiene ningún objeto con esa identidad",
        "die Zeichnung hat kein Objekt mit dieser Kennung",
        "le dessin n'a aucun objet avec cet identifiant",
        "il disegno non ha alcun oggetto con quell'identità",
        "図面にその識別子のオブジェクトはありません",
        "图纸中没有该标识的对象",
        "o desenho não tem nenhum objeto com essa identidade",
    ],
    [
        "the job does not have the layer the object is moved to",
        "el trabajo no tiene la capa a la que se mueve el objeto",
        "der Auftrag hat die Ebene nicht, in die das Objekt verschoben wird",
        "le travail n'a pas le calque où l'objet est déplacé",
        "il lavoro non ha il livello in cui è spostato l'oggetto",
        "移動先のレイヤーがジョブにありません",
        "作业中没有对象要移入的图层",
        "o trabalho não tem a camada para onde o objeto é movido",
    ],
    [
        "the power is over the power of the layer",
        "la potencia supera la potencia de la capa",
        "die Leistung liegt über der Leistung der Ebene",
        "la puissance dépasse celle du calque",
        "la potenza supera quella del livello",
        "出力がレイヤーの出力を超えています",
        "功率高于图层的功率",
        "a potência é superior à potência da camada",
    ],
    [
        "the speed is under the speed of the layer",
        "la velocidad es inferior a la de la capa",
        "die Geschwindigkeit liegt unter der der Ebene",
        "la vitesse est inférieure à celle du calque",
        "la velocità è inferiore a quella del livello",
        "速度がレイヤーの速度を下回っています",
        "速度低于图层的速度",
        "a velocidade é inferior à da camada",
    ],
    [
        "the speed is over the limit of the machine",
        "la velocidad supera el límite de la máquina",
        "die Geschwindigkeit liegt über der Grenze der Maschine",
        "la vitesse dépasse la limite de la machine",
        "la velocità supera il limite della macchina",
        "速度が機械の上限を超えています",
        "速度超过机器上限",
        "a velocidade ultrapassa o limite da máquina",
    ],
    [
        "there are more passes than the machine allows",
        "hay más pasadas de las que permite la máquina",
        "es sind mehr Durchgänge, als die Maschine erlaubt",
        "il y a plus de passes que la machine n'en permet",
        "ci sono più passate di quante la macchina consenta",
        "パス数が機械の許す回数を超えています",
        "加工遍数超过机器允许值",
        "há mais passagens do que a máquina permite",
    ],
    [
        "the resulting settings are not valid or are over a limit of the machine",
        "los ajustes resultantes no son válidos o superan un límite de la máquina",
        "die entstehenden Einstellungen sind ungültig oder über einer Grenze der Maschine",
        "les réglages obtenus ne sont pas valables ou dépassent une limite de la machine",
        "le impostazioni risultanti non sono valide o superano un limite della macchina",
        "結果の設定が無効か、機械の上限を超えています",
        "最终设置无效或超过机器上限",
        "as definições resultantes não são válidas ou ultrapassam um limite da máquina",
    ],
];

/// What a code means in a language; `None` for a text that is not one of [`CODES`].
pub fn meaning(code: &str, lang: Lang) -> Option<&'static str> {
    let at = CODES.iter().position(|c| *c == code)?;
    Some(WORDS[at][lang as usize])
}

/// An error or a note that has one of the codes (`[where: ]CODE: detail`) as it is said in a language. `None` when the text has no code of the objects or the language is English,
/// which is the language the text is already in.
pub fn localize(text: &str, lang: Lang) -> Option<String> {
    if lang == Lang::En {
        return None;
    }
    let start = text.find("PHOENIX-LASER-OBJ-")?;
    let (before, rest) = text.split_at(start);
    let (code, detail) = rest.split_once(": ")?;
    let said = meaning(code, lang)?;
    Some(format!("{before}{code}: {said} ({detail})"))
}
