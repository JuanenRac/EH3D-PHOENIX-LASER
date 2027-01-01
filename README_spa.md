<!-- =============================================================================
EH3D-PHOENIX-LASER
Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
GPL-3.0-or-later - see LICENSE
============================================================================= -->

<p align="center">
  <img src="images/EH3D_PHOENIX_LASER_BANNER.svg" alt="EH3D-PHOENIX-LASER banner" width="100%">
</p>

# <img src="images/brand/icon-64.png" alt="" width="40" height="40" align="absmiddle"> EH3D-PHOENIX-LASER
<p align="center"><a href="README.md">🇺🇸 English</a> | 🇪🇸 <b>Español</b> | <a href="README_fra.md">🇫🇷 Français</a> | <a href="README_ita.md">🇮🇹 Italiano</a> | <a href="README_deu.md">🇩🇪 Deutsch</a> | <a href="README_zho.md">🇨🇳 中文</a> | <a href="README_jpn.md">🇯🇵 日本語</a> | <a href="README_por.md">🇵🇹 Português</a></p>

### Grabado láser desde una imagen y corte desde un dibujo: tramado, G-code de trama, contornos SVG y DXF y rejilla de calibración

<p align="center">
  <img src="https://img.shields.io/badge/License-GPL%203.0--or--later-blue.svg" alt="GPL 3.0 or later">
  <img src="https://img.shields.io/badge/Stack-Rust-DEA584.svg" alt="Rust">
  <img src="https://img.shields.io/badge/Languages-8-00E5FF.svg" alt="Languages">
  <img src="https://img.shields.io/badge/Version-0.3.0-0f6cbd.svg" alt="Version">
  <img src="https://img.shields.io/badge/Maturity-functional-4CAF50.svg" alt="Maturity">
</p>

---

**Comprobación de honestidad - lo que funciona hoy:** una biblioteca Rust y un programa de línea de comandos (`phoenix-laser`) con 1659 pruebas que se ejecutan en un ordenador: convierte una imagen en puntos por tramado y escribe el G-code de un láser que quema línea a línea con potencia dinámica y sobrerrecorrido, lee dibujos SVG, DXF y LBRN2 y escribe el G-code que corta sus contornos (los de dentro primero, con el ancho del haz, puentes y varias pasadas) y graba sus formas con líneas, con los ajustes de cada capa en un fichero, quema texto, códigos QR y códigos de barras, comprueba un programa contra los límites de la máquina y escribe una rejilla de prueba de potencia contra avance. Tiene una ventana (se compila con `--features gui`), el marco de paneles de la suite con trece paneles y cuatro espacios de trabajo, que abre una imagen o un dibujo, muestra el recorrido del láser, permite cambiar los ajustes y exporta el G-code; la ventana no la ha visto una persona en una pantalla. El lector de proyectos LBRN2 se midió con doce proyectos reales de un fabricante de láseres (los doce se leen y la única imagen que hay entre ellos se decodifica y se graba por puntos; el sentido de su eje y nunca se confirmó con una pieza real). También puede enviar un programa al plugin láser del servidor de EH3D y seguir, detener o parar el trabajo (`phoenix-laser server`), probado solo contra un doble del servidor. **Nada de esto se ha ejecutado en un láser real**: nada hecho con esos proyectos ni con otra cosa se cortó o quemó en una máquina.

---

> **Estado de seguridad:** este programa no maneja ninguna máquina por sí mismo y no es un sistema de seguridad: escribe G-code, lo comprueba y puede enviarlo al plugin láser del servidor de EH3D, que por defecto simula el láser y puede configurarse para manejar un controlador GRBL real (`laser_grbl_jobs`, apagado por defecto; no probado en una máquina). Lo que produce debe revisarlo una persona antes de ejecutar nada en una máquina; nada de esto se ha ejecutado en hardware real.


## 📋 De un vistazo

| | |
|---|---|
| Versión | `0.3.0` |
| Madurez | Funcional |
| Pruebas | 1659 |
| Pila tecnológica | Rust |
| En hardware real | No probado: nada de esto se ha ejecutado en una máquina |

**Ir a:** [Resumen](#-resumen) · [Arquitectura](#-arquitectura) · [Inicio rápido](#-inicio-rápido) · [Pruebas](#-pruebas) · [Estructura](#-estructura-del-repositorio) · [Relacionados](#-proyectos-relacionados)

## 🚦 Estado del proyecto

Cada línea es una parte de este repositorio y la luz dice hasta dónde llega hoy. Se escribe con lo que el repositorio puede demostrar (pruebas, compilaciones, ejecuciones), no con lo previsto.

🟢 Hecho y verificado · 🟡 Funciona, con límites conocidos · 🟠 Hecho a medias o sin verificar · 🔴 Sin hacer o sin funcionar

| Área | Estado | Qué significa aquí |
|---|---|---|
| Núcleo | 🟡 | convierte una imagen en puntos por tramado y escribe el G-code de un láser que quema línea a línea con potencia dinámica y sobrerrecorrido, lee dibujos SVG y DXF y los corta o graba por capas (contornos ordenados, ancho del haz, puentes, pasadas, rayado) y una rejilla de prueba de potencia contra avance; probado en un ordenador con entradas normales y dañadas, no con una colección de ficheros reales. |
| Línea de comandos | 🟡 | `phoenix-laser` (`engrave`, `calibrate`, `info`, `cut`, `vector`, `layers`) ejecuta las mismas funciones que la biblioteca e imprime el resultado; cada error vuelve como mensaje y un código de salida distinto de cero. |
| Pruebas | 🟡 | 1659 pruebas pasan (`cargo test`), con casos normales, casos límite y entradas dañadas. |
| Seguridad | 🟡 | Rust seguro y simple (`forbid(unsafe_code)`): nada entra en pánico con los ficheros recibidos y un valor malo es un error con su motivo. |
| Ventana | 🟠 | Escrita (egui, `--features gui`) como el marco de paneles de la suite: abrir o soltar una imagen o un dibujo SVG, DXF o LBRN2, ver el recorrido del láser (el corte en un color, el desplazamiento atenuado), editar la tabla de capas, los modos de texto, código QR, código de barras, marcas, marco y foco, una rejilla de calibración, zoom y desplazamiento, estimar el tiempo, comprobar, informe, enviar al servidor, exportar; su lógica está probada, pero no la ha visto una persona en una pantalla. |
| Hardware real | 🔴 | No probado: nada de esto se ha ejecutado en una máquina. |
| Documentación | 🟡 | README en ocho idiomas, el registro de cambios y las dos imágenes dibujadas desde `docs/`. |

## 🎯 Resumen

* **La imagen** (`eh3d-image`): PNG (gris, color, transparente, 8 o 16 bits) y PGM (texto y binario) se convierten en niveles de gris, con las partes transparentes como blanco y el tamaño limitado para que un fichero hostil no pida gigabytes; `resize` promedia los píxeles para que un punto sea tan grande como el haz.
* **Los puntos** (`src/dither.rs`): umbral, o difusión de error de Floyd-Steinberg o Atkinson; las pruebas comprueban que se conserva la oscuridad de un gris (un gris medio quema la mitad de los puntos) y que el blanco no quema nada y el negro lo quema todo.
* **El láser** (`src/raster.rs`, `src/calibrate.rs`): una línea tras otra, de izquierda a derecha y luego de derecha a izquierda, `M4` con `S0` mientras viaja y la potencia elegida donde quema, un sobrerrecorrido fijo o calculado con la aceleración (v al cuadrado entre 2a) y una rejilla de cuadrados con una potencia por columna y un avance por fila para hallar lo que conviene a un material.
* **La cabecera y los números de todo fichero de G-code** (`src/gcode_out.rs`): el fichero empieza con líneas de comentario que dicen el generador y su versión, las unidades (mm, G21), la imagen de la que se hizo con su SHA-256 y las herramientas (el láser y su potencia); una rejilla de calibración dice que no tiene origen. Un número se escribe de una sola manera (como mucho tres decimales, sin `-0`) y un valor que no es finito se rechaza en vez de escribirse como `NaN` o `inf`. Después el programa empieza con `G21`, `G90`, `G54` y `G94`. `G54` cambia el origen activo de la máquina: ponga el cero de las primeras coordenadas de trabajo antes de ejecutar. Ningún comando sobrescribe un fichero de salida que ya existe salvo que se añada `--replace`.
* **`--dry-run`:** `engrave` calcula el resultado y lo cuenta (puntos, líneas, tramos, longitud quemada, tiempo) sin escribir el fichero de salida, que entonces puede omitirse.
* **Los dibujos** (`src/svg.rs`, `src/dxf.rs`, `src/flatten.rs`, `src/vector.rs`): un subconjunto seguro de SVG (trazados con todas sus órdenes, formas, transformaciones, grupos, unidades y un `use` de un elemento del mismo fichero) y las entidades de un DXF (líneas, polilíneas con arcos, arcos, círculos, elipses, splines, bloques con sus inserciones, unidades) se convierten en formas en milímetros; los scripts, las imágenes, un `use` de otro fichero, las entidades declaradas y todo lo desconocido se omiten o se rechazan, el tamaño, la profundidad y el número de elementos (cuenta lo que trae un `use`) y de puntos están limitados por los ajustes, un `use` que vuelve a sí mismo es un error, y las curvas se convierten en tramos rectos dentro de una tolerancia.
* **Corte y grabado** (`src/order.rs`, `src/offset.rs`, `src/cut.rs`): las formas se agrupan por capa (DXF) o color (SVG); cada grupo se corta (líneas sueltas unidas, los contornos que están dentro de otro primero, el menor desplazamiento, el ancho del haz descontado del lado correcto, puentes sin cortar, varias pasadas con el foco avanzando) o se graba (formas cerradas rellenas de líneas con un ángulo, por la regla par-impar) con sus propios ajustes. `phoenix-laser layers DRAWING --accel A` da además el tiempo de cada capa con el cabezal frenando y acelerando en cada esquina a `A` mm/s2 (y cuánto quema el láser), contado con la vista previa del programa.
* **El fichero de ajustes** (`src/vconfig.rs`, `docs/vector-settings.md`): todo valor que se afina (los límites de los lectores, la máquina, los ajustes de cada capa) está en un fichero de texto simple que se comprueba línea a línea; nada de eso está en el código.
* **La prueba de enfoque** (`src/calibrate.rs`, `[focus]` en el fichero de ajustes): `phoenix-laser focus` quema una escalera de líneas cortas, cada una con el cabezal a otra altura, y la línea más nítida muestra dónde está enfocado el haz; el paso de altura no tiene valor por defecto (qué es abajo depende de la máquina), la potencia obedece el límite de potencia y el cabezal vuelve a su primera altura. Con `--powers 10,20,30` (hasta 10 potencias) graba en cambio una rejilla de enfoque: las mismas líneas una vez por cada potencia, una columna al lado de otra, para leer qué potencia graba la línea más fina a la altura del enfoque; el cabezal va una sola vez a cada altura y graba todas las columnas de esa fila, y cada potencia obedece el límite de potencia.
* **La rejilla de prueba de un material** (`src/calibrate.rs`, `[calibrate]` en el fichero de ajustes): `phoenix-laser calibrate --material NOMBRE --materials FICHERO` reparte las potencias y las velocidades de la rejilla alrededor de lo que dice el material de la biblioteca, dentro de los límites y sin repetir valores, y `--labels` quema la potencia de cada columna y la velocidad de cada fila junto a los cuadrados con una letra de trazos, de modo que la rejilla se pueda leer después sobre el material; un material por encima de un límite se rechaza, nunca se baja. Con un material las cifras salen por defecto (`--no-labels` las quita) y la potencia y la velocidad mínimas de la escalera son las claves `min_power_percent` y `min_feed_mm_min`.
* **Texto** (`src/text.rs`, `[text]` en el fichero de ajustes): `phoenix-laser text OUT.nc --text TEXTO` quema un nombre, un número de serie o una marca con una fuente de trazos del programa (mayúsculas, cifras, espacio y `. , - + / : ! ? ( ) = _ '`, los signos `" # $ % & * ; < > @ [ ] \ | ° ± µ €`, las mayúsculas acentuadas y `Ø Å ß ¡ ¿`; la minúscula se quema como mayúscula, un salto de línea empieza una fila) y sin fichero de fuente. La altura de una mayúscula, los huecos entre letras y filas, la potencia, la velocidad y las pasadas son ajustes; un carácter que la fuente no tiene, un texto de más de `max_chars` caracteres, una altura por encima de `max_height_mm`, una potencia o una velocidad por encima del límite, o un trabajo que saldría de la cama se rechazan, nunca se recortan, y el texto no se escribe nunca en un comentario del programa. Las filas de un texto de varias líneas pueden alinearse a la izquierda, al centro o a la derecha (`--align`), el texto puede grabarse como imagen en espejo para el reverso de vidrio o acrílico (`--mirror`) y se rechaza un grabado que tardaría más de `max_minutes`.
* **Código QR** (`src/qr.rs`, `[qr]` en el archivo de ajustes): `phoenix-laser qr OUT.nc --text DATOS` graba unos datos como un código QR propio del programa (versiones 1 a 4, de 21 a 33 módulos por lado, en modo byte, con los cuatro niveles de corrección de errores de Reed-Solomon y la máscara de menor penalización), rellenando cada módulo oscuro con líneas; el símbolo se ha leído de vuelta con un decodificador independiente en todas sus versiones y niveles, y las pruebas lo leen de vuelta con su propio lector. El lado del módulo, la distancia entre líneas, el nivel, la potencia, la velocidad, las pasadas y los límites son ajustes; unos datos por encima de `max_bytes`, una versión por encima de `max_version`, un símbolo mayor que `max_size_mm`, un relleno de más de `max_lines` movimientos, una potencia o una velocidad por encima del límite o un trabajo fuera de la cama se rechazan, nunca se recortan ni se reducen, y los datos nunca se escriben en un comentario del programa. `--print` muestra el símbolo como texto. Desactivado por defecto: `--invert` graba los módulos claros (con `--border-modules`, un borde grabado alrededor), `--mirror` graba la imagen en espejo para el reverso de vidrio o acrílico, `--overscan-mm` lleva el cabezal hasta cada línea y más allá con el láser apagado (se rechaza si saldría de la cama) y se rechaza un grabado que tardaría más de `max_minutes`.
* **Código de barras** (`src/barcode.rs`, `[barcode]` en el archivo de ajustes): `phoenix-laser barcode OUT.nc --text DATOS` graba unos datos como un código de barras Code 128 propio del programa (los caracteres del espacio a `~` en el juego B, y un texto de una cantidad par de cifras en el juego C, de la mitad de ancho, con su símbolo de control), rellenando cada barra con líneas a lo largo de su altura; las pruebas lo leen de vuelta con su propio lector, pero no se ha leído con un escáner. El ancho de la barra más estrecha, la altura, la distancia entre las líneas, la potencia, la velocidad, las pasadas y los límites son ajustes; un byte que no es un carácter imprimible, más de `max_chars` caracteres, un código más ancho que `max_width_mm`, un relleno de más de `max_lines` movimientos, un grabado que tardaría más de `max_minutes`, una potencia o una velocidad por encima del límite o un trabajo fuera de la cama se rechazan, nunca se recortan ni se reducen, y los datos nunca se escriben en un comentario del programa. `--mirror` graba la imagen en espejo para el reverso de vidrio o acrílico.
* **Trama cruzada** (`src/cut.rs`, `hatch_cross` en una capa): una capa `engrave` con `hatch_cross = on` (o `--cross` en `vector` y `trace`) se rellena una segunda vez con líneas en ángulo recto con las primeras, con el mismo espaciado, en cada pasada, y el límite de líneas vale para cada juego; la energía de un milímetro cuadrado que da la lista de capas se duplica, y la vista previa y la comprobación del programa lo ven como cualquier otro programa.
* **Una línea alrededor de varias formas** (`src/offset.rs`, `phoenix-laser outline`): `outline DRAWING OUT.svg|dxf --offset MM` aleja cada forma cerrada de un dibujo (o las de `--layer NAME`) la distancia indicada y une las formas desplazadas en una sola línea exterior, de modo que un logotipo y su anilla tienen una única línea de corte; la línea se escribe con el dibujo (o sola con `--outline-only`) en una capa propia, en rojo. La unión corta cada borde donde encuentra otro, conserva los trozos que no están dentro de otra forma y comprueba el área del resultado con las formas, así que una línea que salió mal es un error; los agujeros de las formas se dejan fuera y se rechazan más de 20000 bordes en total. Probado con dibujos escritos para las pruebas y con cuadrados al azar de una cuadrícula; no se ha cortado nada.
* **Trabajo dividido en zonas** (`src/job.rs`, `phoenix-laser split`): `split DRAWING OUT.nc --zone W,H` calcula el programa de `cut` (las capas, el kerf, las pestañas, las pasadas y el enfoque como dicen los ajustes) y lo corta en los programas de una cuadrícula de zonas de W por H mm, para una pieza mayor que la cama o un trabajo que se mueve bajo el cabezal entre pieza y pieza: cada zona se escribe como `OUT-rRcC.nc` y se desplaza para quemarse donde se quema la primera. Un movimiento que cruza la línea entre dos zonas se corta ahí, uno a lo largo de ella se quema una sola vez, el cabezal viaja con el láser apagado hasta donde empieza cada parte y el enfoque se fija de nuevo en cada zona; cada programa se comprueba antes de escribir el primero, y se rechazan un trabajo que cabe en una zona, más de 400 zonas o un lado fuera de 1 a 10000 mm. Probado con dibujos escritos para las pruebas y con trabajo al azar (la longitud quemada de las zonas suma la del conjunto); no se ha cortado nada, y no se hace nada con el ancho del haz ni con el juego del material en las líneas.
* **Los objetos de un dibujo** (`src/objects.rs`, `phoenix-laser objects`): cada forma que dan los lectores de SVG, DXF y LBRN2 lleva la identidad del objeto del fichero del que viene (el `id` de un elemento SVG, `h` y el handle de una entidad DXF, `o` y el lugar de una forma de un proyecto; una repetida recibe `~2`, `~3`), la misma cada vez que se lee el mismo fichero, y un nombre cuando el fichero lo da (la etiqueta de un elemento SVG); `objects DRAWING` los lista con su capa y su tamaño. Es la base de los ajustes de un solo objeto; por sí sola no cambia nada.
* **Ajustes de un solo objeto** (`src/objects.rs`, `docs/objects-contract.md`): `--objects FILE` (una sección `[object ID]` por objeto) y `--object ID=power:20,passes:2` en `cut`, `vector` y `split` cambian la potencia, la velocidad, las pasadas, el modo o la capa de un objeto indicado por la identidad que lista `objects`. Un objeto solo puede quedar más seguro que su capa: su potencia no puede superar la de la capa, su velocidad no puede ser inferior a la de la capa, las pasadas se quedan dentro del límite de la máquina y nada supera los límites del perfil ni del material; un valor por encima de lo permitido es un error con un código estable (`PHOENIX-LASER-OBJ-...`), o se devuelve al límite con una nota cuando el trabajo dice `on_excess = clamp`. Un objeto con ajustes propios es una operación más, después de las de su capa, y el programa se comprueba como cualquier otro. El fichero tiene límites de tamaño, líneas y overrides. El contrato para el servidor y los clientes se propone en `docs/objects-contract.md`; la ventana aún no edita overrides.
* **El marco del trabajo** (`src/frame.rs`, `[frame]` en el fichero de ajustes): `phoenix-laser frame` escribe un programa que recorre el rectángulo del trabajo con el láser apagado, desde un tamaño o desde la caja de lo que quema un programa G-code, para ver dónde caerá; una potencia piloto débil exige `--confirm-laser-on` cada vez, tiene tope del 5 % (`max_pilot_percent` de `[frame]` cambia el tope) y obedece el límite de potencia, y un marco fuera de la cama se rechaza.
* **Marcas de posicionamiento** (`src/frame.rs`, `[marks]` en el archivo de ajustes): `phoenix-laser marks OUT.nc --size W,H` graba una L en cada esquina del rectángulo del trabajo (sobre sus bordes, o `margin_mm` por fuera) y, con `--centre-cross`, una cruz en el centro, con poca potencia, para poder volver a colocar el material en el mismo sitio y alinear un segundo trabajo con el primero. A diferencia del marco, las marcas se graban: la potencia y la velocidad obedecen los límites de la máquina, y se rechazan un brazo más largo que la mitad de un lado del rectángulo o unas marcas que saldrían de la cama, nunca se recortan. La longitud de los brazos, el margen, la potencia, la velocidad y las pasadas son ajustes. `phoenix-laser align PICTURE.pgm --size W,H --px-per-mm S` encuentra las marcas en una imagen del lecho tomada desde arriba y dice cuánto se alejan de donde deberían estar (el desplazamiento que se suma al origen del trabajo y el giro), y rechaza una imagen en la que falta una marca, está demasiado lejos o gira demasiado; solo se ha probado con imágenes que dibuja `--simulate`, nunca con una cámara real.
* **La vista previa** (`src/preview.rs`): `phoenix-laser preview` lee un programa G-code (propio o ajeno), imprime los movimientos, la longitud quemada y recorrida, la caja, las potencias y un tiempo que cuenta el frenado en las esquinas, avisa de lo que parece peligroso (láser encendido en un movimiento rápido, sin avance, potencia por encima de la plena, trabajo fuera de la cama, sin final) y dibuja el recorrido como un SVG; las pruebas releen lo que escribe el grabado y comprueban la misma longitud. Con `--laser-watts W` (la potencia del láser a plena potencia) dice además la energía que graba el programa, a partir de la potencia de cada movimiento como parte de `--smax` durante el tiempo que graba, y su potencia media.
* **La biblioteca de materiales** (`src/materials.rs`, `examples/materials.cfg`): lo que conviene a cada material y forma de trabajo se escribe una vez en un fichero de texto (`[material NOMBRE]`: potencia, velocidad, pasadas, paso de enfoque, ancho del haz, rayado, tamaño del punto, tramado y curva de tonos) y se elige con `--material NOMBRE --materials FICHERO`; las opciones de la línea de comandos mandan sobre él y el límite de potencia vale sobre los dos. `phoenix-laser materials FICHERO` lista la biblioteca.
* **El límite de potencia** (`src/safety.rs`, `max_power_percent` en `[machine]`, `--max-power`): un programa cuya potencia pasa del límite se rechaza con un error que nombra la capa o la opción, nunca se baja sin avisar; el límite es 100 % hasta que un fichero o una opción diga menos.
* **Perfiles de máquina** (`[profile NAME]` en el fichero de ajustes, `--profile NAME`): quien tiene dos máquinas, o cambia el módulo láser por otro, guarda un perfil para cada una (el recorrido de la cama, el límite de potencia, el límite de velocidad, el valor de potencia máxima y los vatios); el perfil elegido es la máquina, y `--max-speed` acompaña a `--max-power`: una velocidad por encima del límite se rechaza, nunca se baja.
* **Contornos desde una imagen** (`src/trace.rs`, `[trace]` en el fichero de ajustes): `phoenix-laser trace` sigue el contorno de un logotipo, una silueta o una plantilla en vez de quemarlo punto a punto; los niveles de gris se separan con un umbral, el borde se halla con marching squares de precisión subpíxel, se simplifica hasta que ningún punto queda a más de `simplify_mm` de la línea y se descartan las motas; el resultado es una capa de un dibujo, que se corta (o se rellena con líneas) con los mismos ajustes y las mismas comprobaciones, y el tamaño de la imagen, los trozos de borde, los contornos y los puntos están todos limitados.
* **Tonos, materiales y límites en la ventana** (`src/window.rs`): las casillas de la curva de tonos (gamma, contraste, brillo, invertir y autonivel) trabajan la imagen con la misma función que la línea de comandos; una biblioteca de materiales se carga desde un fichero (o la que nombre `PHOENIX_LASER_MATERIALS`) y elegir un material rellena las casillas de potencia, velocidad, punto, tramado, tonos y cada capa de un dibujo; los límites de potencia y de velocidad también son casillas y un valor por encima se rechaza, nunca se baja. Los valores iniciales salen del fichero de ajustes (`[tone]`, `[machine]`).
* **Materiales editados en la ventana** (`src/window.rs`, `src/materials.rs`): la sección de materiales permite editar, copiar, crear desde las casillas (potencia, velocidad, punto, sobrerrecorrido, tramado y curva de tono) y borrar un material, y crear una biblioteca nueva; una casilla para cada clave del fichero recoge los valores, y al guardar se reescribe la sección de ese material en su sitio (o se añade al final) sin tocar los comentarios, las líneas en blanco, el orden, los finales de línea ni los demás materiales. Se rechaza, con la clave nombrada y el fichero intacto, un valor fuera de su rango, un nombre vacío, demasiado largo o ya usado, y un fichero que no sea UTF-8 o no sea una biblioteca válida, sin recortar nunca; borrar necesita una segunda pulsación, y una biblioteca nueva nunca se escribe sobre un fichero que ya existe.
* **La prueba de enfoque en la ventana** (`src/window.rs`): un modo con las casillas de la sección `[focus]` (la altura de la primera línea, el paso, el número y la longitud de las líneas, su separación, la velocidad y la potencia); la prueba se calcula con la misma función que `phoenix-laser focus`, su potencia y su velocidad obedecen los límites, no hay paso por defecto porque hacia dónde es abajo depende de la máquina, y un aviso de que la prueba mueve Z queda en las notas. Una casilla para las potencias de la rejilla (hasta 10, separadas por comas) hace que la ventana grabe la rejilla de enfoque de `focus --powers`: las líneas una vez por cada potencia, una columna para cada una; la casilla de la potencia única no se usa entonces, y se rechaza una potencia que no sea mayor que 0 y hasta 100, que supere el límite o que sobre en número.
* **Texto en la ventana** (`src/window.rs`): un modo con una caja para las palabras y las cajas de la sección `[text]` (la altura de una mayúscula, la letra más alta, las separaciones entre letras y filas, la potencia, la velocidad, las pasadas y el máximo de caracteres); el texto se calcula con la misma función que `phoenix-laser text`, desde el origen de la máquina, así que una letra que la fuente no tiene, un texto por encima de un límite, una potencia o una velocidad por encima del límite de la máquina o un trabajo fuera de la cama (cuando el archivo de ajustes la da) se rechaza y la línea de estado dice por qué; se escribe como `text.nc` con la cabecera de la línea de comandos. La alineación de las filas, el interruptor de espejo y la duración máxima también están en la ventana.
* **Código QR en la ventana** (`src/window.rs`): un modo con una caja para los datos, la elección del nivel de corrección de errores y las cajas de la sección `[qr]` (el lado del módulo, la distancia entre líneas, la potencia, la velocidad, las pasadas, el máximo de bytes, la versión y el lado máximos, y el máximo de movimientos de grabado); el símbolo se calcula con la misma función que `phoenix-laser qr`, desde el origen de la máquina, así que unos datos que no caben, un símbolo por encima de un límite, una potencia o una velocidad por encima del límite de la máquina o un trabajo fuera de la cama (cuando el archivo de ajustes la da) se rechaza y la línea de estado dice por qué; se escribe como `qr.nc` con la cabecera de la línea de comandos. Los interruptores de invertido y de espejo y las casillas del borde, del tramo de aceleración y de la duración máxima también están en la ventana.
* **Marcas de posicionamiento en la ventana** (`src/window.rs`, `[marks]` en el fichero de ajustes): un modo con casillas para el tamaño del rectángulo, el brazo de cada L, el margen, la potencia, la velocidad y las pasadas y un interruptor para la cruz del centro (un fichero de ajustes rellena las casillas de `[marks]`); las marcas se calculan con la misma función que `phoenix-laser marks` desde el origen de la máquina, y se rechaza un brazo más largo que medio lado, una potencia o una velocidad por encima del límite o unas marcas fuera de la cama, con la casilla o el motivo en la línea de estado. Se escribe como `marks.nc` con la cabecera de siempre.
* **Código de barras Code 128 en la ventana** (`src/window.rs`, `[barcode]` en el fichero de ajustes): un modo con una casilla para los datos, un interruptor para la imagen en espejo y las casillas de la sección `[barcode]` (el ancho de la barra más estrecha, la altura, la separación entre líneas, la potencia, la velocidad, las pasadas y los límites; un fichero de ajustes las rellena); el código se calcula con la misma función que `phoenix-laser barcode` desde el origen de la máquina, y se rechazan datos que no sean texto imprimible o sean demasiado largos, un código por encima de un límite, una potencia o una velocidad por encima del límite de la máquina o un trabajo fuera de la cama, con la casilla o el motivo en la línea de estado. Se escribe como `barcode.nc` con la cabecera de siempre.
* **El marco en la ventana** (`src/window.rs`, `[frame]` en el fichero de ajustes): un modo que enmarca la imagen o el dibujo abierto con el láser apagado; el margen, las vueltas y la velocidad son casillas. Una potencia piloto mayor que 0 enciende el láser, así que la ventana pregunta y no se calcula ni se escribe nada hasta que la persona responde que sí, cada vez (cambiar una casilla, cambiar de modo o escribir el fichero retira la respuesta), bajo el tope de `max_pilot_percent`, el límite de potencia y la cama.
* **La vista previa en la ventana** (`src/window.rs`): todo G-code que calcula la ventana lo cuenta la misma vista previa que `phoenix-laser preview` (movimientos, longitud quemada y recorrida, un tiempo que cuenta las esquinas con la aceleración de la casilla y lo que parece peligroso, como el trabajo fuera de la cama del fichero de ajustes), y un programa de cualquier origen (`.nc`, `.ngc`, `.gcode`, `.gc`, `.tap`) se puede abrir o soltar en la ventana para ver su trayectoria y sus notas. Se lee como texto, no se ejecuta nunca y no se vuelve a escribir. La potencia del láser se puede escribir en una casilla (el fichero de ajustes y un perfil de máquina la rellenan desde `laser_watts`; 0 significa que no se conoce): la vista previa dice entonces también la energía que quema el programa y su potencia media, como hace `phoenix-laser preview --laser-watts`, y un valor que no sea un número de 0 a 1000 se rechaza.
* **El contorno en la ventana** (`src/window.rs`, `[trace]` en el fichero de ajustes): un modo que sigue el contorno de la imagen abierta con la misma función que `phoenix-laser trace` y lo corta, o rellena sus formas con líneas, como una capa llamada `trace`; las casillas son el umbral, la simplificación y la pieza mínima, con un interruptor para una tinta clara; la potencia y la velocidad son las de las casillas del láser y obedecen los límites, y los límites de la imagen (`max_pixels`, `max_contours`, `max_segments`) son los del fichero de ajustes, de modo que una imagen demasiado detallada es un error y no un programa lento.
* **El perfil de máquina en la ventana** (`src/window.rs`, `[profile NAME]` en el fichero de ajustes): una lista en el panel lateral con las máquinas del fichero; la elegida es la máquina, como la deja `--profile`, de modo que las casillas del valor de potencia plena y de los límites de potencia y velocidad toman sus valores y la cama del perfil es la que comprueban el marco y la vista previa. Lo que un perfil omite viene de `[machine]`, un perfil que no está en el fichero no cambia nada, y los límites siguen rechazando una potencia o una velocidad por encima.
* **La rejilla desde un material en la ventana** (`src/window.rs`, `[calibrate]` en el fichero de ajustes): el modo de calibración lista los materiales de la biblioteca; con uno elegido, la rejilla se reparte alrededor de su potencia y su velocidad con la misma escalera que `phoenix-laser calibrate --material` (cajas para los pasos, el margen y la potencia y la velocidad mínimas, dentro de ellas y de los límites), y un interruptor quema las cifras junto a los cuadrados con la altura de su caja. Sin ninguno elegido es la rejilla de las dos listas, como antes.
* **La comprobación del programa en la ventana** (`src/window.rs`, `[verify]` en el fichero de ajustes): un programa de G-code que se abre para verlo lo comprueba también `phoenix-laser verify` con los límites de la ventana y la cama del fichero de ajustes, y el panel lateral dice si pasa (con el comienzo de su SHA-256) o qué está mal; una caja guarda el sobrerrecorrido que se permite fuera de la cama con el láser apagado (0 por defecto, hasta 100 mm), y un programa que quema fuera de la cama falla diga lo que diga la caja.
* **La comprobación de un programa** (`src/verify.rs`): `phoenix-laser verify PROGRAMA.nc` lee un programa G-code (de este programa o de otro) como texto, no lo ejecuta nunca, y da el SHA-256 del fichero exacto, lo que hace y un veredicto: solo pasa bajo el límite de potencia y de velocidad de la máquina, dentro de la cama (el trabajo fuera falla; `--overscan-mm` o `overscan_mm` en `[verify]` deja que el cabezal se pase de la cama esa distancia con el láser apagado, como el sobrebarrido de otro programa, y quemar fuera de la cama falla siempre), con el láser apagado en cada movimiento rápido y avance en cada movimiento que quema. `--json` da el informe para que otro programa lo guarde junto a una autorización ligada a ese hash, con el perfil de máquina, el SHA-256 del fichero de ajustes de donde vienen los límites y los nombres de las comprobaciones hechas, y el código de salida es 1 cuando falla. `report` escribe esa comprobación como algo que leer antes de un trabajo, en el idioma de `--lang` (inglés, español, alemán, francés, italiano, japonés, chino o portugués de Portugal): el SHA-256, los movimientos y el tiempo, la potencia y la velocidad máximas frente a los límites, la energía, si el material estaba verificado, las zonas prohibidas y los enclavamientos, y un veredicto.
* **Una comprobación atada al programa que se autorizó** (`src/verify.rs`): `phoenix-laser verify PROGRAMA.nc --expect-sha256 HASH` hace fallar el programa cuando su SHA-256 no son los 64 dígitos hexadecimales dados, y dice cuál tiene, de modo que un programa cambiado después de mirarlo no se ejecuta por error; el fallo está también en el informe JSON.
* **Zonas prohibidas, enclavamientos, el informe y la lista de ajustes** (`src/guard.rs`, `src/report.rs`, `src/contract.rs`): los rectángulos de la cama que un programa debe evitar (`[zone NOMBRE]`) y el estado de la parada de emergencia, el cerramiento y la asistencia de aire según lo dice el fichero de ajustes (`[interlocks]`) hacen fallar la comprobación e impiden enviar un programa, un trabajo vectorial y un disparo de prueba; lo que se envía al servidor se limita al 40 % de la potencia salvo que `[send]` diga otro límite; `phoenix-laser report` escribe la comprobación para leerla antes de un trabajo, en ocho idiomas; `phoenix-laser settings` lista cada ajuste para que otro programa lo lea. No se ha probado ningún sensor ni una parada de emergencia real.
* **Envío al servidor de EH3D** (`src/server.rs`, `[server]` en el fichero de ajustes): `phoenix-laser server send PROGRAMA.nc` envía un programa G-code como trabajo del plugin `laser` de EH3D-SERVER, con el cliente compartido de la suite (`eh3d-serverclient` de EH3D-COMMON: las claves `server_address`, `server_token`, `server_machine`, `server_timeout_s`, `server_retries` y `server_mdns`, reintentos con pausas crecientes, una petición que crea algo nunca se envía dos veces y las negativas del servidor se cuentan por su código en el idioma del sistema). Antes de salir, el programa se comprueba contra los límites de la máquina de los ajustes (el límite de potencia y de velocidad, la cama) y uno que falla no se envía; `--follow` espera hasta que el trabajo termina; `status`, `job`, `pause` y `resume` preguntan por la máquina y el trabajo y lo detienen o lo dejan seguir; `stop` es la PARADA DE EMERGENCIA de la máquina láser: el trabajo termina al instante y la máquina queda bloqueada, de modo que no admite ningún programa, ni se le envía ninguno, hasta que un administrador ejecuta `release`. El token nunca se imprime (puede estar en la variable `PHOENIX_LASER_SERVER_TOKEN`) y viaja en claro por HTTP simple. Los comandos locales no se tocan. Probado contra un doble del plugin láser, en memoria y en un socket de este ordenador; el plugin del servidor simula por defecto y solo maneja un controlador GRBL real con `laser_grbl_jobs` encendido, y nada de esto se ha ejecutado con un láser real. `phoenix-laser server vector DRAWING.svg|dxf` envía un dibujo como trabajo vectorial (los trazados y una operación por capa, comprobados antes contra los límites de los ajustes) y `phoenix-laser server test-fire --power-percent P --confirm-fire` dispara el láser un instante para encontrar el foco (el servidor lo rechaza mientras corre un trabajo, mientras una parada de emergencia retiene la máquina, con el recinto abierto o la asistencia de aire apagada, y por encima de su propio límite). La clave de este puesto (`server_station_key`, solo escritura, en la sección Servidor) va con el inicio de sesión para que el servidor lo cuente como hecho en el taller; a una dirección `https://` solo se conecta con el certificado del servidor anclado por su huella (`server_tls_pin`; `server_tls_pinning = off` acepta cualquier certificado, solo para banco). El token del servidor se guarda en el llavero del sistema (Administrador de credenciales de Windows, llavero de macOS o Secret Service), no en el fichero de ajustes; un token que esté en el fichero se traslada allí la primera vez. Sin llavero se queda en el fichero, legible solo por su dueño, con un aviso (`server_token_keychain = off` lo deja en el fichero).
* **Ancho del haz, rayado, subcapas y pruebas de material con el servidor** (`src/server.rs`, probado solo contra el servidor de pruebas, nunca en un láser): `server vector` envía cada subcapa como una operación más y, cuando el servidor los admite (`laser_vector_shape`, apagado de serie en él), el ancho del haz de un corte y el rayado de un grabado; `server material-tests` lista los resultados de pruebas de material guardados en el servidor y `server material-test-add TEST.json` guarda uno. La ventana hace lo mismo (**Preparar**, **Pruebas de material**): lee la lista al pulsar el botón, guarda un resultado nuevo y escribe en una capa la potencia, la velocidad y las pasadas de uno (y su intervalo, como separación del relleno, y su ancho de haz, cuando la prueba los tiene), y lo rechaza si pasa de un límite; no envía nada al láser. No se ha visto en pantalla.
* **Envío al servidor desde la ventana** (`src/window.rs`, `src/linkpane.rs`, `[server]` en el fichero de ajustes): la sección de la ventana para el servidor muestra el panel de la suite (la dirección, el token, la máquina, los límites del enlace, el estado del enlace y un inicio de sesión con nombre y contraseña) y su botón envía el programa calculado como trabajo de la máquina láser, muestra cuánto lleva y permite retenerlo, dejarlo seguir o pararlo con un botón de PARADA DE EMERGENCIA (el trabajo termina al instante y la máquina queda bloqueada hasta que un administrador la libera); no se envían un encuadre que enciende el láser y no se confirmó ni un programa que no pasa la comprobación de los límites, y un programa abierto solo para verlo se envía tal cual únicamente cuando pasa la comprobación y la persona marca la casilla que lo dice. Cerrar la ventana deja el trabajo donde está en el servidor. La parada va por una conexión propia, así que no espera a una consulta al servidor que se ha quedado colgada. La parada sigue disponible mientras no conste que el trabajo ha terminado, también cuando el servidor rechazó otra orden o dejó de contestar; una parada que no llega se vuelve a enviar y un aviso grande pide usar la parada de emergencia física. Probado solo contra el doble del servidor. Si se cierra con una parada pedida que el servidor todavía no ha recibido, antes pregunta (seguir esperando o salir igualmente), porque la parada no se vuelve a enviar cuando el programa termina.
* **Disparo de prueba desde la ventana** (`src/winfire.rs`, `src/testfire.rs`, `[test_fire]` en el fichero de configuración): apagado salvo `button = on`, que ningún proyecto puede poner. El botón pide confirmación y después dispara solo mientras el puntero lo mantiene pulsado, a poca potencia (1 % de fábrica), como una serie de pulsos cortos que terminan solos: soltar, perder el teclado, cerrar la ventana, una pantalla colgada o un enlace cortado no envían ningún pulso más, y una pulsación dura 5 s como mucho. En una máquina cuyos trabajos van a su controlador real cada pulso es un trabajo que la persona autoriza. Probado solo contra el sustituto del servidor, nunca en un láser.
* **Proyectos LBRN2** (`src/lbrn2.rs`, `docs/lbrn2.md`, `examples/lbrn2_survey.rs`): `cut`, `vector`, `layers` y `convert` (y la ventana) leen también proyectos `.lbrn2`. Los rectángulos, los trazados (tramos rectos y curvas de Bézier), los grupos con sus transformaciones y el contorno de un texto pasan a ser un dibujo en milímetros; cada capa del proyecto pasa a ser una fila de la tabla con su potencia, velocidad (el proyecto tiene mm/s, la tabla mm/min), pasadas, distancia de relleno y orden como sugerencias sobre las que siguen valiendo los límites de la máquina, y una capa que no se envía al láser se omite. Las imágenes dentro de un proyecto (un PNG o un PGM en base64) se decodifican dentro de unos límites y se graban por puntos con `phoenix-laser engrave PROYECTO.lbrn2 OUT.nc` (la potencia y la velocidad de la capa de la imagen se usan cuando la línea de comandos no da ninguna, y un valor por encima del límite se rechaza, nunca se baja); también se leen una elipse y un polígono (escritos solo a partir de los nombres de sus atributos, un prototipo), los puentes de una capa y el contador del texto variable, y una imagen por encima de un límite o en otro formato, y las formas de un tipo no visto en los ejemplos reales, se dejan fuera y se cuentan en las notas con un código estable. El formato se lee según el comportamiento de doce proyectos reales, sin especificación, y el eje y se toma como el de un SVG salvo que `lbrn2_flip_y = off` diga otra cosa: el sentido nunca se confirmó con una pieza real, y cada lectura lo dice en sus notas. `phoenix-laser text OUT.nc --text 'N{counter:4} {name}' --csv FICHERO.csv` (o `--counter INICIO,PASO,CUANTOS`, o `--counter-project PROYECTO.lbrn2`) escribe un programa por cada fila de un fichero CSV, todos comprobados antes de escribir el primero, y `--preview` muestra el texto de cada fila sin escribir nada. `cargo run --release --example lbrn2_survey -- CARPETA` lee todos los ficheros `.lbrn2` de una carpeta y dice cuáles se leen, cuáles no y por qué, y qué elementos y atributos contienen los ficheros que el lector no usa.
* **Ficheros de prueba, el formato antiguo de proyectos y los preajustes como texto** (`src/testfiles.rs`, `src/presets.rs`, `src/dxf.rs`, `src/lbrn2.rs`): el lector de DXF dibuja el contorno de un `HATCH` y de un `SOLID`; los proyectos `.lbrn` (el formato antiguo, con los trazados escritos como elementos `V` y `P`) se leen como los `.lbrn2` y sus textos se dibujan con la fuente de trazos; `--project-layers` da a las capas de un proyecto su potencia, velocidad y pasadas en la línea de comandos; `calibrate` admite rangos (`--powers 20:80:20`); `phoenix-laser matrix` escribe la matriz de potencia contra velocidad como un proyecto con una capa por cada pareja; `phoenix-laser ytest` escribe el proyecto que enseña hacia dónde apunta el eje Y; un libro de preajustes se guarda como texto y lo lista `phoenix-laser presets`. No se ha quemado nada: la matriz y la prueba del eje Y no se han abierto en otro programa.
* **La ventana de paneles** (`src/panels.rs`, `src/gui.rs`): la ventana es el marco de paneles de la suite (`eh3d-dock`): trece paneles (adjuntos, vista, capas, ajustes del trabajo, propiedades, biblioteca, materiales, encuadre, máquina, simulación y tiempo, trabajo, informe y consola) que se pueden quitar, volver a poner, mover, agrupar en pestañas, hacer flotar, plegar y maximizar; cuatro espacios de trabajo por tareas, no por niveles de experiencia (Preparar, Ejecutar, Revisar y Compacto); una barra de menús con Archivo, Editar, Ver, Herramientas, Ventana y Ayuda; y, fuera de todo panel para que ningún espacio de trabajo pueda ocultarlos, el paro del trabajo y el estado de los enclavamientos. La disposición se guarda en el fichero de ajustes como líneas que empiezan por `dock.`, que el lector de los ajustes deja en paz. Los paneles, los espacios de trabajo y los menús son datos con pruebas; la ventana no la ha visto una persona en una pantalla.
* **Una cinta con cuatro vistas** (`src/gui/ribbon.rs`, `src/gui/ribbonui.rs`, `src/gui/ribbonwin.rs`): **Preparar**, **Revisar**, **Ejecutar** y **Máquina**, una por tarea, sustituyen a la antigua barra de botones. Cada botón tiene un dibujo hecho para este programa y sus palabras, en el carmesí del programa, responde al puntero y solo está cuando sirve para algo. La parada de emergencia es el primer botón de cada vista, por encima de cualquier ventana, y se puede pulsar mientras se sigue un trabajo en el servidor o cuando los ajustes nombran el servidor y la máquina; la pausa y la reanudación de ese trabajo también están en la cinta. Lo que aún no existe se lista en una ventana propia sin nada que pulsar (`docs/NOT_YET.md`). Se compila y se prueba sin pantalla; no se ha mirado en una pantalla.
* **Preajustes enlazados a las capas, ajuste en vivo y diario de trabajos en la ventana** (`src/winpresets.rs`, `src/winlive.rs`, `src/winjournal.rs`, `src/gui/toolwin.rs`): un libro de preajustes se lee y se escribe en un archivo propio (nunca sobre otro archivo), un preajuste se copia a una capa o se enlaza a ella (la ventana avisa si una capa enlazada se cambió a mano) y un cambio del preajuste llega a todas las capas enlazadas o a ninguna. El ajuste en vivo escribe en la tabla de capas una potencia y una velocidad más bajas; solo las sube si `[live]` deja el rango por encima de 100 %, tras una confirmación para los porcentajes escritos, y nunca por encima de los límites de la máquina o del servidor. El diario añade una línea del programa exacto que se calculó, con el veredicto de la comprobación; una línea dice lo que una persona dice que se grabó y no prueba nada. El botón «Enviar al trabajo en marcha» (y `server adjust`) pide al servidor que cambie el trabajo que corre, dentro de los límites que el servidor da para él y tras una confirmación de lo que sube la potencia o frena el cabezal; solo se ha probado con un doble del servidor. Compilado y probado sin pantalla; aún no se ha mirado en una. Con `[presets] book` en el fichero de ajustes (activado de serie: un fichero en tu carpeta de ajustes) la ventana lee ese libro, escribe en él cada enlace y vuelve a dar sus valores a las capas enlazadas al abrir un dibujo.
* **Puntos de partida de la base común de materiales** (`src/commonmat.rs`, característica `common-machining`): un material, un tipo de láser (diodo o CO2), cortar o grabar, la potencia del láser en vatios y el espesor dan la potencia, la velocidad y las pasadas que tiene la base común, tal como las tiene, con la nota de que nadie las probó en una máquina siempre a la vista, y los motivos cuando el material no debe encontrarse con un láser (entonces no hay respuesta). Fuera del rango que conoce la base tampoco hay respuesta, nunca una suposición. La característica está activa por defecto (la compilación está fijada a una versión de EH3D-COMMON que tiene el módulo `machining`); `--no-default-features` la deja fuera.
* **Subcapas** (`src/sublayers.rs`, `[sublayer CAPA/ETIQUETA]` en el fichero de ajustes): una capa puede trabajarse más de una vez, por ejemplo un relleno y luego un contorno, cada pasada con su propio modo, potencia, velocidad, pasadas, paso de foco y trama. Una subcapa parte de los ajustes de su capa y los límites de la máquina la retienen igual que a una capa (un error nombra la capa y la etiqueta, y nada se baja en silencio); el trabajo va primero grabando y al final cortando, cada tipo por su `order`, y `layers` lista las pasadas con su tiempo. El servidor recibe solo las capas, y lo dice.
* **Dónde va el trabajo, su marco y su tiempo** (`src/job.rs`, `[job]` en el fichero de ajustes): el trabajo se coloca por uno de los nueve puntos de su caja (`anchor`), o se deja donde se dibujó con `align = page`; el marco del trabajo es su caja con el margen de `[frame]`, trazado con el láser apagado y rechazado si saliera de la cama; el tiempo es un rango, desde cada movimiento a su propio avance sin frenado hasta el tiempo de la vista previa con el frenado en cada esquina a `accel_mm_s2`, y las pasadas están en ambos.
* **Preajustes y ajuste en vivo** (`src/presets.rs`, `src/live.rs`, `[live]` en el fichero de ajustes): un preajuste de un material y un espesor se asigna a una capa (una copia) o se vincula a ella (la capa sigue al preajuste; un cambio dice a qué capas llegó y se rechaza entero si una no puede aceptarlo). Los valores de la base común se usan tal cual, marcados como no probados en una máquina, y las segundas cifras de otras fuentes no se usan salvo que se pidan. El ajuste en vivo de potencia y velocidad es un cálculo retenido por cuatro límites (su propio rango, que por defecto nunca sube un valor, la máquina, el servidor y el piloto) que dice qué límite retuvo un valor; nada se envía a una máquina.
* **El informe en la ventana** (`src/window.rs`): el informe de `phoenix-laser report` se puede hacer a partir del programa que la ventana ha calculado, en el idioma de la ventana, y se descarta cuando cambia cualquier cosa.
* **Tramado ordenado** (`src/dither.rs`): `--dither bayer` (también en la ventana) decide cada punto por su lugar y su gris con una matriz de Bayer de 8 x 8, así que el patrón es regular y el mismo gris quema siempre los mismos puntos; las pruebas comprueban que cada nivel de la matriz aparece una vez y que se conserva la oscuridad de un gris.
* **Una comprobación que lee como el controlador** (`src/preview.rs`, `src/verify.rs`): los espacios dentro de un número no cuentan; `M3` encendido mientras el cabezal espera, se pausa o termina, un comando `$` dentro del programa, una parte que no se puede leer, `G93`, los códigos M que otros controladores usan para un láser, los caracteres que GRBL obedece al instante y un programa demasiado largo para leerlo entero hacen fallar `verify`, y ninguna otra nota puede sacar un peligro del informe. También falla lo que el controlador rechazaría (los comentarios entre paréntesis no se anidan, palabras que no conoce, palabras que no pueden compartir línea, una línea demasiado larga, una suma de control), un movimiento después de `M2` y escribir lo que el controlador conserva (`G10`, `G28.1`, `G30.1`); las órdenes y la ventana no escriben ningún programa que no pase la comprobación (`src/gate.rs`), y nunca se escribe una potencia mayor que la pedida.
* **Ajustes del controlador y alarmas** (`src/grblset.rs`, `src/grblcodes.rs`): `phoenix-laser controller` compara la respuesta guardada a `$$` con la máquina (modo láser, potencia máxima `$30`, potencia mínima, pulgadas, recorrido), `verify --controller` lo añade al veredicto y `phoenix-laser explain` dice qué significa una alarma o un error, en los ocho idiomas; no se envía nada a ninguna máquina y no se ha probado con listados ni alarmas de un controlador real.
* **Primera puesta en marcha de un láser** (`src/testcli.rs`): `phoenix-laser checklist` enumera, en ocho idiomas, los pasos que una persona hace antes de la primera quema (extintor, gafas, parada de emergencia, enclavamientos, ajustes del controlador, la comprobación, el marco y una primera quema con la potencia más baja); solo imprime y no comprueba nada. Tiene un paso para las zonas prohibidas, y `--sign NOMBRE --journal LOG` anota en el diario que una persona firmó la lista; `[interlocks] require_first_run` (apagado de serie) impide entonces enviar nada hasta que se escriba `first_run = done`.
* **Refrigeración, clase del láser y cámara sobre la cama** (`src/guard.rs`, `src/report.rs`, `src/camera.rs`): `[interlocks] require_cooling` (apagado de serie) detiene el envío, el disparo de prueba y `verify` salvo que `cooling = on`; `[machine] laser_class` se dice en el informe, que siempre avisa de gafas, humos, fuego y de que el programa no es un sistema de seguridad; `phoenix-laser camera` calibra la perspectiva y la lente de una cámara con una imagen de un tablero de puntos (`[camera]`) y redibuja una imagen como vista desde arriba para `align`. Solo lee ficheros de imagen: no se ha usado ninguna cámara, las imágenes de las pruebas son simuladas. La ventana tiene un panel **Cámara**, un simulador: dibuja una imagen simulada del tablero (nunca una de una cámara), la calibra, la muestra como la vería la cámara o desde arriba, y dibuja encima el borde de la cama y la caja del trabajo (`src/wincamera.rs`).
* **Macros y vista para gafas naranjas** (`src/macros.rs`, `src/window.rs`): `[macros] file` (ninguno de fábrica) da a la ventana botones que envían líneas propias a la máquina del servidor; solo pasan movimientos con `G0`, esperas, unidades y aire, así que ninguna macro puede encender el láser, y cada pulsación hay que autorizarla antes. `[machine] preview_theme = goggles_450nm` (o una casilla de la ventana) dibuja la vista previa sin azul, para un diodo de 450 nm. Solo simulador: no se probó en una controladora ni se miró con gafas.
* **Copias en rejilla, diario de trabajos y cambios de la controladora** (`src/repeat.rs`, `src/journal.rs`, `src/grblset.rs`): `phoenix-laser repeat` copia un dibujo en una rejilla con una separación libre y lo escribe como SVG o DXF, para cortarlo como cualquier otro dibujo; `phoenix-laser journal` anota, solo cuando se le pide, el SHA-256 de un programa, si pasa la comprobación, el material y quién lo anotó, y vuelve a encontrar ese programa exacto; `controller --compare` enumera qué cambió entre dos respuestas guardadas a `$$`, primero los ajustes del haz. Una línea del diario no prueba que se haya quemado nada, y nada se ha probado en una máquina. Con `[journal] auto = on` en los ajustes (apagado por defecto) también se anota solo una línea tras escribir o enviar un programa; un fichero que no sea un diario nunca se pisa.
* **Imágenes en más formatos y una serie desde el texto de un proyecto** (`src/picfmt.rs`, `docs/lbrn2.md`): un BMP (también comprimido por tramos), la primera imagen de un GIF y un JPEG (secuencial o progresivo) se leen como imágenes, en un proyecto y con `engrave`, con decodificadores escritos para este programa (también se leen ficheros PBM, PGM, PPM, PAM, TGA, QOI y TIFF; un JPEG aritmético o sin pérdida y cualquier otro formato se rechazan con un código); `engrave --crop IZQUIERDA,ARRIBA,DERECHA,ABAJO` recorta un porcentaje de cada borde; el gamma, el contraste y el brillo de una imagen de un proyecto y el tramado de su capa se usan cuando la línea de órdenes y el material no dicen nada; y `phoenix-laser text --project-text PROYECTO.lbrn2 --csv FICHERO.csv` hace una serie con el texto de un proyecto, cuyos huecos como `{NOMBRE}` nombran las columnas del fichero. Los decodificadores solo se han probado con imágenes hechas para las pruebas.
* **Colocación automática y ajustes de la controladora por un puerto** (`src/nest.rs`, `src/grblport.rs`): `phoenix-laser nest` coloca las piezas de un dibujo (un contorno cerrado con todo lo que lleva dentro) en una plancha, en filas de cajas, con una separación y un margen y un giro de un cuarto de vuelta si se permite, y escribe un SVG o un DXF; una pieza que no cabe es un error y no se escribe nada. La ventana tiene un botón Anidar (con un dibujo abierto) con las mismas casillas (`src/winnest.rs`): el resultado es un fichero aparte que se puede abrir desde la misma ventana. `phoenix-laser grbl` lee los ajustes de una controladora GRBL (`$$`) y escribe unos pocos, entre ellos el modo láser `$32`, por un puerto de red o un simulador en memoria: solo salen `$$`, `?` y `$N=V`, una escritura se pide dos veces y un ajuste del haz o del movimiento una tercera, la controladora debe estar en reposo y lo escrito se vuelve a leer. Un puerto serie solo lo abre una compilación con la característica `serial` (los paquetes publicados la llevan; desde el código, `--features serial`), y sigue apagado sin `[grbl] serial = on` y `--confirm-open` en cada uso, porque puede reiniciar la controladora; `grbl ports` lista los puertos. Nada se ha probado en una controladora ni en un puerto serie reales. `phoenix-laser nest --by shape` coloca las piezas por su contorno (una pieza pequeña entra en la muesca de una mayor, nunca en un agujero). `--in-holes` (apagado de serie) mete antes las piezas pequeñas en los agujeros vacíos de las mayores. `phoenix-laser rotary` (`src/rotary.rs`) reproduce un programa en un rodillo simulado que ocupa el lugar del eje Y y dice cuánto da la vuelta a la pieza, a qué velocidad gira el rodillo y el `$101` que necesita la pieza; con `--roller-diameter` la pieza descansa sobre dos rodillos, y no escribe nada salvo que `--write OUT.nc` pida una copia estirada del programa; nada se ha probado en un rotativo real.
* **Aire asistido, posprocesadores, agujeros y más imágenes** (`src/cut.rs`, `src/postproc.rs`, `src/nest.rs`): `air_command = m7|m8` en `[machine]` junto con `air = on` en una capa escribe `M7` o `M8` y `M9` alrededor de esa capa (ambos apagados de serie). `phoenix-laser post` reescribe un programa para Smoothieware o Marlin, o para una descripción propia que solo son datos y no puede encender el láser; no envía nada. `nest --in-holes` mete piezas pequeñas en agujeros. También se leen un JPEG con una pasada por componente y un TIFF en CMYK o en color de 16 bits. Nada se ha probado en una máquina ni en una controladora. En la ventana, la tabla de capas tiene una casilla **Aire** por capa, sin marcar salvo que los ajustes pidan el aire; escribe las mismas órdenes, las elecciones se guardan con el proyecto `.eh3d` (un proyecto anterior se lee como antes) y, sin `air_command`, la ventana avisa de que no se escribe ninguna orden.
* **El patrón de relleno de un achurado DXF** (`src/dxf.rs`, `[read] dxf_hatch_fill`): con el ajuste activado, las líneas del patrón de un `HATCH` (ángulo, punto base, separación y trazos, la rotación y la escala del patrón, huecos por la regla par-impar) se dibujan dentro de su contorno como trazos de su capa; viene desactivado porque cada línea se quema, y un relleno sólido no se achura.
* **Más partes de un dibujo y cambios desde la línea de órdenes** (`src/hpgl.rs`, `src/reshape.rs`, `src/text.rs`): los ficheros de trazador HP-GL (`.plt`, `.hpgl`) son dibujos con una capa por pluma; la fuente de trazos tiene las mayúsculas acentuadas y los signos de las etiquetas; se dibujan los textos DXF alineados, ajustados y centrados, los atributos de bloque y los bordes curvos de los sombreados; los textos SVG conservan sus líneas, y se siguen las reglas de estilo que miran alrededor de un elemento y `currentColor`. `--only-layer`, `--skip-layer`, `--scale`, `--turn` y `--flip` cambian un dibujo al leerlo, `nest --copies N` coloca copias de una pieza, y `layers --json` y `objects --json` dan las listas a otro programa. Probado con ficheros escritos para las pruebas; no se ha quemado nada.
* **Más series, imágenes y colocación** (`src/series.rs`, `src/series_cli.rs`, `src/picmore.rs`, `src/nest.rs`, `src/rotary.rs`): `text`, `qr` y `barcode` hacen series con fechas y horas, contadores en hexadecimal, base 36 o letras, una selección de filas, nombres de fichero tomados de una columna, todas las filas en una plancha con sus cantidades y un contador guardado en un fichero. `engrave` gira, voltea o dimensiona una imagen por su altura, y se aplica la orientación que guarda una foto. `nest` llena una plancha de copias, sigue en más planchas y deja libres las zonas de los ajustes. Una zona puede tener un margen (`margin_mm`), y `matrix` rechaza cuadros por encima de los límites de potencia o velocidad. Probado con ficheros hechos para las pruebas; no se ha grabado nada.
* **Potencia dinámica o constante** (`src/lasermode.rs`): `laser_mode = m4|m3` en `[machine]`, en un perfil o en la ventana. `M4` es el valor por defecto; con `M3` los programas llevan entradas y salidas con el láser apagado, la comprobación avisa de dónde la potencia constante quema más, y el controlador debe estar en modo láser (`$32=1`) en ambos. Sin probar en una máquina.
* **Pruebas de separación de líneas y de anchura del haz** (`src/calibrate.rs`): `phoenix-laser interval` rellena una fila de cuadrados con distintas separaciones y `phoenix-laser kerf` corta un rectángulo en tiras cuyo hueco da la anchura del haz; solo se escriben si superan la comprobación, y no se ha quemado nada.
* **En la máquina y tras una prueba** (`src/winshop.rs`, `src/libedit.rs`): la ventana lee una respuesta guardada a `$$` y entonces no escribe ni envía nada que esta contradiga, explica las alarmas y tiene las pasadas extra de las capas; `report --controller` dice qué respondió el controlador o que no se leyó; `record` y `merge` hacen crecer una biblioteca de materiales sin sobrescribir nada sin preguntar; un corte se puede perforar (`perf_cut`, `perf_gap`) y las líneas dobles cortarse una vez (`merge_doubled`). El interruptor `s_max_mismatch_warns` (apagado) deja que un `$30` distinto sea un aviso: una potencia mal escalada puede quemar de más. Nada se ha probado en una máquina. La ventana también puede repetir el dibujo en rejilla y escribir sus pasadas extra en el fichero de ajustes; `server vector` envía puentes o perforado cuando el servidor dice que los admite.
* **Más tramados y líneas cortadas dos veces** (`src/dither.rs`, `src/cut.rs`): Jarvis, Stucki, Sierra y Burkes (también en la ventana), y un aviso cuando hay tramos de una capa de corte dibujados dos veces. Dos tramas de puntos agrupados, `halftone` (cuadrícula) y `newsprint` (girada 45 grados), son dos formas más, también en la ventana; no se ha grabado nada con ellas.
* **Cómo se queman las líneas de una imagen** (`src/raster.rs`, `[raster]` en el fichero de ajustes): `engrave --grayscale` da a cada punto una potencia entre una mínima y la del grabado, `--one-way` recorre todas las líneas en el mismo sentido, `--scan-offset` desplaza las líneas de vuelta, `--dot-correction` descuenta el ancho del haz en cada tramo, `scantest` escribe cuadrados para elegir el desfase y `preview --density` dibuja la dosis de cada celda. Todo está apagado por defecto; no se ha quemado nada.
* **La curva de tonos** (`src/tone.rs`): antes de hacer los puntos se pueden estirar los grises a todo el rango (`--auto-level`), cambiar el contraste y el brillo, curvarlos con un gamma o invertirlos, con una sola tabla de 256 entradas; con los valores por defecto la imagen no cambia en absoluto.
* **Un G-code comprobado:** el programa de un dibujo se comprueba línea a línea antes de entregarse: ningún láser encendido durante un movimiento rápido ni sin velocidad, ninguna `S` por encima de la potencia máxima, ningún movimiento fuera de la cama, `M5` al final; el fichero nunca se escribe sobre el dibujo ni sobre los ajustes de los que procede.
* **Proyectos de la suite** (`src/eh3dfile.rs`, `docs/eh3d-project.md`): `phoenix-laser project` guarda el trabajo en la rama `laser/` de un proyecto `.eh3d`, un solo fichero con una rama por programa: `save` pone allí el dibujo, los ajustes, la biblioteca de materiales y los programas; `import` conserva byte a byte un dibujo de otro programa (LBRN2, LBRN, SVG o DXF) con un informe de lo leído, lo no leído y lo que se pierde al exportar; `take` copia un contorno o una malla de otra rama, como `cad/`, con el hash y el formato de su origen, y `list` y `open` avisan cuando está desactualizado; `open` y `extract` escriben ficheros sin sobrescribir ninguno. Solo se escribe `laser/`: las demás ramas, conocidas o no, conservan sus bytes. Solo se ha probado con proyectos inventados.
* **El proyecto en la ventana** (`src/suitewin.rs`, `eh3d_project::suiteview`, `docs/eh3d-project.md`): Archivo > Proyecto de la suite (.eh3d) abre un proyecto, lo guarda y lo guarda con otro nombre conservando todas las ramas, importa un fichero guardando el original, toma un fichero de otra rama, extrae una rama y lista las ramas. Lo desactualizado y lo firmado queda a la vista; antes de escribir sobre un proyecto que no se abrió allí, una rama que cambió desde que se leyó o una firma, la ventana pregunta (Escape dice que no e Intro no escribe). Abrir un proyecto nunca relaja los límites, los enclavamientos ni el servidor de los ajustes propios, y un fichero de ajustes con el token del servidor no se pone en un proyecto. La lógica está probada sin pantalla; ninguna persona ha probado las entradas en una pantalla. Un proyecto que otro programa ha guardado desde que se leyó aquí no se sobrescribe, tampoco si se guardó mientras una pregunta esperaba: la ventana lo dice y ofrece volver a leerlo o guardar con otro nombre.
* **Teclas propias y ficheros cambiados fuera** (`src/userkeys.rs`, `src/outside.rs`): una línea `key.<entrada> = <atajo>` (o `none`) en el fichero de ajustes cambia la tecla de una entrada de los menús, por ejemplo `key.tools.compute = Ctrl+K`. La tecla necesita Ctrl o Alt, o es de función; la parada sigue en F12 y Escape, y una línea que toma la tecla de otra entrada o del marco se rechaza y la ventana dice por qué. Las líneas se leen al abrir la ventana. Si el fichero de ajustes, el libro de preajustes, un fichero de objetos o un G-code ya escrito fue cambiado por otra cosa desde que la ventana lo leyó o escribió, la orden de guardar no escribe nada y nombra el fichero; repetida, escribe. Nadie lo ha probado en pantalla.
* **Adjuntos del proyecto** (panel «Adjuntos», el crate `eh3d-attachpanel` de EH3D-COMMON): está en Ver y en Archivo > Proyecto de la suite, sobre el proyecto con el que trabaja la ventana. Las hojas de datos, los manuales y cualquier otro archivo guardado en el proyecto `.eh3d` se listan, se adjuntan (un archivo o solo un enlace), se ligan a una pieza, se extraen y se quitan tras una pregunta, y se ven al lado de la lista (páginas PDF, imágenes, texto y el texto de documentos de ofimática). Los programas, scripts, archivos con macros, comprimidos, HTML, SVG y tipos desconocidos preguntan antes de salir del proyecto; un programa o un script no se abre nunca, nada se descarga y un archivo de ajustes con el token del servidor no se adjunta. El paquete lleva la biblioteca de PDF (PDFium) con sus licencias. Ninguna persona lo ha probado en una pantalla. Se puede soltar un archivo sobre el panel, y sus límites se leen del fichero de ajustes (`attachments.max_mb`, `viewer.max_*_mb`).

## 🧩 Papel en EH3D

EH3D-PHOENIX-LASER es un programa de la EH3D Fabrication Suite. Funciona como biblioteca y línea de comandos y, compilado con `--features gui`, como ventana con el aspecto que comparten los demás programas de la suite. Lee y escribe ficheros simples, así que puede usarse solo o entre los demás programas.

## 🏛️ Arquitectura

<p align="center">
  <img src="images/architecture.svg" alt="Arquitectura de EH3D-PHOENIX-LASER: quién lo usa, qué contiene y de qué depende" width="100%">
</p>


Cómo encajan las partes de este repositorio: quién lo usa, qué contiene y de qué depende. La imagen se dibuja desde `docs/architecture.json` y se comprueba con el código.

## 🖼️ Capturas de pantalla

Estas imágenes las toma el propio programa con `--shot` (véase Inicio rápido).

<p align="center">
  <img src="images/screens/window-vector.png" alt="Corte de un dibujo: el recorrido del láser sobre la placa de los ejemplos, con la tabla de capas debajo" width="100%">
</p>

<p align="center">
  <img src="images/screens/window-engrave.png" alt="Grabado de una imagen: los puntos del degradado de los ejemplos coloreados por su potencia" width="100%">
</p>

<p align="center">
  <img src="images/screens/window-run.png" alt="El panel de la máquina: la respuesta guardada del controlador, su interruptor y la caja que explica una alarma" width="100%">
</p>

## ✨ Funciones

* **Biblioteca y línea de comandos:** cada orden de `phoenix-laser` es una función de la biblioteca, así que otro programa de la suite puede llamarla sin lanzar un proceso.
* **Línea de comandos estricta:** una opción mal escrita (`--powr`) o una palabra de más es un error que la nombra, no algo que se ignora; si no, el programa haría su salida con los valores por defecto.
* **Pruebas con entradas dañadas:** las pruebas también dan ficheros vacíos, basura, números enormes y ficheros cortados, y ninguna puede provocar un pánico.
* **Sin adivinar:** un valor que no tiene sentido es un error que dice cuál y por qué, nunca un resultado que solo lo parece.
* **Sin código unsafe:** `#![forbid(unsafe_code)]` en la biblioteca y el programa.

## 🔒 Seguridad y protección

| Amenaza | Defensa |
|---|---|
| Un fichero dañado, cortado o vacío | sin pánico: las pruebas cortan una entrada válida en cada posición y dan basura |
| Un número sin sentido (negativo, no finito, absurdamente grande) | se rechaza con un error que nombra el valor; nada se redondea hasta parecer plausible |
| Uso inseguro de memoria | Rust seguro y simple con `forbid(unsafe_code)` |
| Un dibujo hostil (scripts, entidades declaradas, anidamiento profundo, millones de puntos, números enormes) | los scripts, las imágenes y los enlaces nunca se ejecutan ni se descargan; una entidad declarada es un error; el tamaño, la profundidad, los elementos, las formas, los puntos y los tramos de una curva están limitados; una forma con un punto fuera de rango se deja fuera |
| Un programa que podría encender el láser sin velocidad o por encima de la potencia máxima | cada programa se comprueba línea a línea antes de entregarse y el que falla no se escribe |
| Una potencia mayor de la que debe recibir la máquina o el material | el límite de potencia (`max_power_percent`, `--max-power`) rechaza un programa que lo pase con un error que nombra la capa o la opción; nunca se baja sin avisar |
| Una biblioteca de materiales rota o enorme | el fichero tiene límite de tamaño y de número de materiales; un valor fuera de rango, una clave desconocida o un nombre repetido es un error que nombra la línea; la salida nunca se escribe sobre ella |
| Un programa G-code ajeno que se lee antes de ejecutarlo | la vista previa solo lee texto, con límite de tamaño, nunca ejecuta ni descarga nada, ignora los números absurdos y avisa de láser encendido en un movimiento rápido, sin avance, potencia por encima de la plena, trabajo fuera de la cama y sin final |
| Que el láser se encienda solo para colocar el trabajo | el marco se recorre con el láser apagado (sin potencia, el husillo nunca encendido); una potencia piloto exige `--confirm-laser-on` en cada ejecución, aunque la pida el fichero de ajustes, queda en el tope o por debajo (5 % si `max_pilot_percent` no dice otro), bajo el límite de potencia y se apaga antes de que acabe el programa |
| Un cabezal enviado en el sentido equivocado de Z por una prueba de enfoque | el paso de altura no tiene valor por defecto y la prueba se rechaza hasta que la persona lo da; el programa avisa de que mueve Z, el recorrido está limitado (50 mm en total), el cabezal vuelve a la primera altura y la potencia obedece el límite de potencia |
| Un texto demasiado largo, alto o fuerte, o que grabaría fuera de la cama | solo se aceptan los caracteres de la fuente (una letra que no tiene se rechaza, nunca se omite), el número de caracteres, la altura, la potencia y la velocidad se mantienen entre límites que los ajustes pueden estrechar, el trabajo fuera de la cama se rechaza en lugar de recortarse y el texto nunca se escribe en un comentario del programa |
| Unos datos que no caben en el código QR, un símbolo demasiado grande, denso o fuerte, o que grabaría fuera de la cama | la versión, el número de bytes, el tamaño, el número de movimientos de grabado, la potencia y la velocidad se mantienen entre límites que los ajustes pueden estrechar, y lo que los supera se rechaza en lugar de recortarse o reducirse; los datos nunca se escriben en un comentario del programa |
| El fichero de salida elegido sobre el dibujo o los ajustes de los que procede | se rechaza, en la ventana y en las órdenes |
| Un programa enviado a un servidor, un token que podría verse, o una máquina que se detuvo y se vuelve a arrancar | el programa se comprueba contra los límites de la máquina antes de salir y uno que falla no se envía; el token nunca se imprime (ni en un mensaje ni en un `Debug`), viene del fichero de ajustes o del entorno y viaja en claro por HTTP simple, así que es para una red de confianza o un túnel (el programa lo dice cuando la dirección es pública); la parada es la de emergencia, que bloquea la máquina hasta que un administrador la libera, y a una máquina bloqueada no se le envía ningún programa |

**Lo que no se defiende:** un resultado producido sin errores no es un resultado verificado. Nada de esto conoce los límites de una máquina. Informe de una vulnerabilidad en privado (véase [SECURITY.md](SECURITY.md)).

## 🔌 Interfaces

La biblioteca es `eh3d_phoenix_laser` (`use eh3d_phoenix_laser::...`); la línea de comandos es `phoenix-laser`. Las órdenes son estas; cada una imprime su resultado por la salida estándar e informa de un error por la salida de errores con un código de salida distinto de cero. No hay acceso a la red.

```text
phoenix-laser engrave IMAGE OUT.nc --width-mm 50 [--dot-mm 0.1] [--feed 3000] [--power 50] [--smax 1000] [--replace]
              [--dither fs|atkinson|threshold|bayer|jarvis|stucki|sierra|burkes|halftone|newsprint] [--threshold 128] [--overscan MM|auto] [--accel 1000] [--origin X,Y] [--dry-run]
              [--gamma 1] [--contrast 0] [--brightness 0] [--invert] [--auto-level] [--crop LEFT,TOP,RIGHT,BOTTOM] [--turn 90|180|270 | --flip horizontal|vertical] [--height-mm H] [--max-power 100] [--max-speed MM/MIN] [--config FILE] [--profile NAME]
              [--grayscale [--min-power P]] [--one-way] [--scan-offset MM] [--dot-correction MM]
              [--material NAME --materials FILE]
phoenix-laser calibrate OUT.nc --powers 20,40,60,80|20:80:20 --feeds 1000,2000,3000|1000:3000:1000 [--smax 1000] [--max-power 100] [--max-speed MM/MIN] [--config FILE] [--profile NAME] [--replace]
phoenix-laser calibrate OUT.nc --material NAME --materials FILE [--steps 5] [--spread 40] [--labels|--no-labels] [--label-mm 3] [--smax 1000] [--max-power 100] [--max-speed MM/MIN] [--config FILE] [--profile NAME] [--replace]
phoenix-laser matrix OUT.lbrn2 --powers 20:80:20 --feeds 600:2400:600 [--square-mm 8] [--gap-mm 3] [--outline] [--max-power 100] [--max-speed MM/MIN] [--config FILE] [--profile NAME] [--replace]
phoenix-laser ytest OUT.lbrn2 [--replace]
phoenix-laser presets BOOK.cfg [--lang CODE]
phoenix-laser text OUT.nc --text TEXT | --project-text PROJECT.lbrn2 [--text-number N] [--csv FILE.csv] [--counter START[,STEP[,COUNT]] | --counter-project PROJECT.lbrn2] [--preview] [--height-mm 10] [--spacing 25] [--line-spacing 50] [--power 20] [--feed 1000] [--passes 1] [--max-minutes 240] [--align left|center|right] [--mirror] [--origin X,Y] [--bed X,Y] [--smax N] [--fit-width MM] [--replace]
                [--counter-file FILE [--counter-step N] [--counter-count N]] [--rows FIRST-LAST] [--name-by COLUMN] [--sheet COLUMNS[,GAP[,GAP_Y]] [--qty-column COLUMN]] [--date YYYY-MM-DD] [--time HH:MM]
                [--max-power P] [--max-speed MM/MIN] [--config FILE] [--profile NAME]
phoenix-laser qr OUT.nc --text DATA [--ecc L|M|Q|H] [--module-mm 1] [--line-mm 0.1] [--power 20] [--feed 1000] [--passes 1] [--max-minutes 240] [--invert] [--border-modules 0] [--overscan-mm 0] [--mirror] [--origin X,Y] [--bed X,Y] [--smax N] [--print] [--replace]
                [--max-power P] [--max-speed MM/MIN] [--config FILE] [--profile NAME]
phoenix-laser barcode OUT.nc --text DATA [--module-mm 0.4] [--height-mm 10] [--line-mm 0.1] [--power 20] [--feed 1000] [--passes 1] [--max-minutes 240] [--mirror] [--origin X,Y] [--bed X,Y] [--smax N] [--replace]
                [--max-power P] [--max-speed MM/MIN] [--config FILE] [--profile NAME]
phoenix-laser marks OUT.nc --size W,H [--origin X,Y] [--arm-mm 5] [--margin-mm 0] [--power 10] [--feed 1000] [--passes 1] [--centre-cross|--no-centre-cross] [--bed X,Y] [--smax 1000] [--max-power 100] [--max-speed MM/MIN] [--config FILE] [--profile NAME] [--replace]
phoenix-laser info IMAGE
phoenix-laser cut DRAWING OUT.nc [--config FILE] [--project-layers] [--power P] [--speed MM/MIN] [--passes N] [--focus-step MM] [--kerf MM] [--kerf-side none|auto|inside|outside] [--replace]
              [--tabs N] [--tab-width MM] [--smax N] [--overscan MM] [--origin X,Y] [--bed X,Y] [--max-power P] [--max-speed MM/MIN] [--profile NAME] [--material NAME --materials FILE] [--presets BOOK.cfg] [--dpi N] [--tolerance MM] [--dry-run]
              [--objects FILE] [--object ID=key:value,...] [--object-excess reject|clamp]
phoenix-laser vector DRAWING OUT.nc [the options of cut] [--angle DEG] [--spacing MM] [--cross|--no-cross] [--replace]
phoenix-laser layers DRAWING [--config FILE] [--project-layers] [--dpi N] [--accel MM/S2]
phoenix-laser objects DRAWING [--config FILE] [--dpi N] [--tolerance MM]
phoenix-laser split DRAWING OUT.nc --zone W,H [--dry-run] [the options of cut] [--replace]
phoenix-laser convert DRAWING OUT.svg|dxf [--config FILE] [--dpi N] [--tolerance MM] [--replace]
phoenix-laser outline DRAWING OUT.svg|dxf --offset MM [--layer NAME] [--name NAME] [--outline-only] [--config FILE] [--dpi N] [--tolerance MM] [--replace]
phoenix-laser repeat DRAWING OUT.svg|dxf --grid COLUMNSxROWS [--gap MM[,MM]] [--config FILE] [--dpi N] [--tolerance MM] [--replace]
phoenix-laser nest DRAWING OUT.svg|dxf --sheet WIDTH,HEIGHT [--gap MM] [--margin MM] [--rotate none|quarter] [--by box|shape] [--in-holes] [--copies N] [--fill] [--sheets N] [--keep-out] [--json] [--config FILE] [--dpi N] [--tolerance MM] [--replace]
phoenix-laser post PROGRAM.nc OUT --post smoothie|marlin|FILE [--config FILE] [--profile NAME] [--replace]
phoenix-laser rotary PROGRAM.nc --diameter MM [--steps-per-rev N] [--y-steps N] [--max-rpm N] [--roller-diameter MM] [--write OUT.nc [--config FILE]] [--json] [--replace]
phoenix-laser grbl ports | read|write|laser-mode on|off --address HOST:PORT | --serial PORT --confirm-open | --simulator [--set NUMBER=VALUE ...] [--save FILE] [--timeout S] [--confirm-write] [--confirm-dangerous] [--config FILE] [--profile NAME] [--replace]
phoenix-laser trace IMAGE OUT.nc --width-mm W [--threshold 128] [--invert] [--simplify MM] [--min-area MM2] [--engrave] [the options of cut] [--replace]
phoenix-laser materials FILE
phoenix-laser record LIBRARY --material NAME [--power P] [--speed MM/MIN] [--passes N] [--kerf MM | --gap MM [--strips 10]] [--replace] [--max-power P] [--max-speed MM/MIN] [--config FILE] [--profile NAME]
phoenix-laser merge LIBRARY OTHER [--keep-mine|--take-theirs|--keep-both]
phoenix-laser focus OUT.nc --z-step MM [--z-start MM] [--steps 9] [--length 10] [--spacing 2] [--feed 1000] [--power 30 | --powers 10,20,30] [--smax 1000] [--max-power P] [--max-speed MM/MIN] [--config FILE] [--profile NAME] [--replace]
phoenix-laser frame OUT.nc --size W,H | --gcode PROGRAM.nc [--origin X,Y] [--margin MM] [--feed 3000] [--laps 1] [--bed X,Y] [--smax N] [--replace]
              [--pilot P --confirm-laser-on] [--max-power P] [--max-speed MM/MIN] [--config FILE] [--profile NAME]
phoenix-laser verify PROGRAM.nc [--config FILE] [--profile NAME] [--smax N] [--max-power P] [--max-speed MM/MIN] [--bed X,Y] [--overscan-mm MM] [--accel 1000] [--expect-sha256 HASH] [--controller SETTINGS.txt] [--json]
phoenix-laser report PROGRAM.nc [--config FILE] [--profile NAME] [--lang CODE] [--material NAME --materials FILE] [--controller SETTINGS.txt]
phoenix-laser controller SETTINGS.txt [--compare OLDER.txt] [--config FILE] [--profile NAME] [--smax N] [--bed X,Y] [--lang CODE]
phoenix-laser journal add LOG PROGRAM.nc [--material NAME] [--who TEXT] [--note TEXT] [--config FILE] [--profile NAME] [--lang CODE] | list LOG | check LOG PROGRAM.nc
phoenix-laser explain ALARM:n|error:n [--lang CODE]
phoenix-laser checklist [--lang CODE] [--sign NAME --journal LOG]
phoenix-laser camera simulate OUT.pgm [--config FILE] [--size-px W,H] [--tilt T] [--k1 K] [--k2 K] [--dot-mm D] [--lang CODE] [--replace]
phoenix-laser camera calibrate PICTURE OUT.cal [--config FILE] [--threshold 128] [--lang CODE] [--replace]
phoenix-laser camera rectify PICTURE CALIBRATION OUT.pgm --px-per-mm S [--bed W,H] [--config FILE] [--lang CODE] [--replace]
phoenix-laser interval OUT.nc --spacings 0.08:0.2:0.02 --power P --feed MM/MIN [--square-mm 8] [--gap-mm 3] [--label-mm 2|--no-labels] [--smax N] [--max-power P] [--max-speed MM/MIN] [--bed X,Y] [--config FILE] [--profile NAME] [--replace]
phoenix-laser kerf OUT.nc --power P --feed MM/MIN [--strips 10] [--strip-mm 5] [--height-mm 20] [--passes 1] [--smax N] [--max-power P] [--max-speed MM/MIN] [--bed X,Y] [--config FILE] [--profile NAME] [--replace]
phoenix-laser kerf --gap MM [--strips 10]
phoenix-laser scantest OUT.nc --offsets -0.2:0.2:0.05 --power P --feed MM/MIN [--square-mm 8] [--gap-mm 3] [--line-mm 0.2] [--label-mm 2|--no-labels] [--smax N] [--max-power P] [--max-speed MM/MIN] [--bed X,Y] [--config FILE] [--profile NAME] [--replace]
phoenix-laser settings [--json]
phoenix-laser project list FILE.eh3d [--json]
phoenix-laser project save FILE.eh3d [--drawing D] [--config FILE] [--materials FILE] [--program P.nc] [--name NAME] [--id ID]
phoenix-laser project import FILE.eh3d DRAWING [--name NAME] [--id ID]
phoenix-laser project open FILE.eh3d [--into DIR] | take FILE.eh3d BRANCH NAME | extract FILE.eh3d BRANCH DIR
phoenix-laser preview PROGRAM.nc [OUT.svg] [--accel 1000] [--rapid 6000] [--smax N] [--laser-watts W] [--bed X,Y] [--width-px 900] [--density CELL_MM] [--config FILE] [--profile NAME] [--replace]
phoenix-laser align PICTURE.pgm|png --size W,H --px-per-mm S [--origin X,Y] [--arm-mm 5] [--margin-mm 0] [--centre-cross|--no-centre-cross] [--threshold 128] [--max-shift-mm 20] [--max-angle-deg 5] [--replace]
              [--config FILE] [--profile NAME] | --simulate OUT.pgm --size W,H --px-per-mm S [--shift DX,DY] [--turn DEG] [--picture-px W,H]
phoenix-laser server status|release [--address HOST:PORT] [--machine ID] [--config FILE] [--profile NAME]
phoenix-laser server send PROGRAM.nc [--name TEXT] [--follow] [--authorize HASH] | job|pause|resume|stop JOB [--address HOST:PORT] [--machine ID] [--config FILE] [--profile NAME]
phoenix-laser server vector DRAWING.svg|dxf [--name TEXT] [--follow] [--authorize HASH] [--address HOST:PORT] [--machine ID] [--config FILE] [--profile NAME] [--material NAME] [--power P] [--speed MM/MIN] [--passes N]
phoenix-laser server test-fire --power-percent P [--seconds S] --confirm-fire [--authorize HASH] [--address HOST:PORT] [--machine ID] [--config FILE] [--profile NAME]
phoenix-laser server adjust [--power-percent P] [--speed-percent S] [--confirm-raise] [--address HOST:PORT] [--machine ID] [--config FILE] [--profile NAME]
phoenix-laser server material-tests [--material NAME] | material-test-add TEST.json [--address HOST:PORT] [--config FILE] [--profile NAME]
phoenix-laser [gui] [FILE]                       the window (a build with --features gui); with no arguments it opens
```

`DRAWING` es un fichero SVG o DXF. `cut` sigue los contornos (los de dentro primero); `vector` rellena las formas cerradas con líneas y sigue las abiertas; ambos toman los ajustes de cada capa o color de `--config FILE` (véase [docs/vector-settings.md](docs/vector-settings.md)) y una opción de la línea de comandos los cambia en todas las capas. `layers` lista las capas de un dibujo con lo que se haría con cada una. `convert` escribe un dibujo de nuevo como SVG o DXF sencillo (según la extensión de la salida, nunca sobre el dibujo que lee), para que otro programa pueda abrir lo que este ha entendido.

## ⚙️ Configuración

El grabado de una imagen se ajusta con argumentos de la línea de comandos (véase Interfaces) y cada valor por defecto está escrito en la ayuda de la orden (`phoenix-laser help`). El corte y el grabado de un dibujo se ajustan con un fichero de ajustes (`--config FILE`, o «Cargar ajustes» en la ventana): los límites de los lectores, cómo se lee un fichero, el orden de los cortes, la máquina y, para cada capa o color, el modo (cortar, grabar u omitir), la potencia, la velocidad, las pasadas, el avance del foco, el ancho del haz y su lado, los puentes y el rayado. Cada clave, su valor por defecto y su rango están en [docs/vector-settings.md](docs/vector-settings.md) y hay un ejemplo en `examples/plate.cfg`; una clave desconocida o un valor fuera de rango es un error que nombra su línea. Los límites fijos del lector de imágenes están en el código como constantes con nombre y las pruebas los cubren. `phoenix-laser settings` lista cada ajuste (sección, clave, tipo de valor, valor por defecto y si es un ajuste de seguridad) como texto, o como JSON con `--json`, para que otro programa lo lea.

## 🚀 Inicio rápido

Necesita una cadena de herramientas Rust estable (1.88 o más reciente). El repositorio EH3D-COMMON debe estar clonado junto a este: el lector de imágenes se toma de él por ruta.

```bash
cargo build --release
cargo test
cargo run --release -- engrave examples/gradient.pgm examples/gradient.nc --width-mm 16 --dot-mm 0.5 --overscan auto --replace
cargo run --release -- cut examples/plate.svg examples/plate.nc --config examples/plate.cfg --replace
cargo run --release --features gui   # the window
cargo run --release --features gui -- --shot screen.png examples/plate.svg   # a picture of the window
```

Para sacar una captura de la ventana sin abrirla a mano, ejecútelo con `--shot FICHERO.png` (también `--size WxH`, `--theme forge|dark|light`, `--wait N`, `--window NAME`, `--lang CODE`, `--open FILE`, `--replace`): se abre con ese tamaño, guarda el PNG, no guarda ajustes y se cierra solo (código de salida 0 si se escribió el fichero, 1 si no, 2 si los argumentos están mal). `--window NOMBRE` muestra una ventana del programa: `engrave`, `calibrate`, `cut`, `focus`, `frame`, `preview`, `trace`, `text`, `qr`, `marks`, `barcode` (se elige ese modo) o `server` (la sección del servidor queda abierta), así las capturas del README pueden mostrar cada modo. `--window` también acepta `prepare`, `run`, `review` y `compact`, los cuatro espacios de trabajo de los paneles.

**Ayuda > Avisarme de versiones nuevas** (apagado hasta que lo active) pregunta a GitHub como mucho una vez al día por la última release y comprueba su registro firmado; no descarga ni instala nada y no envía nada sobre usted ni sobre sus archivos.

## 🧪 Pruebas

El conjunto tiene 1659 pruebas (`cargo test`, ejecutadas en Windows y Linux en el CI). Comprueban los casos normales, los casos límite y las entradas dañadas: ficheros vacíos, basura y ficheros cortados nunca provocan un pánico. El CI ejecuta además `cargo fmt --check`, `cargo clippy` con las advertencias como errores y `python -I tools/ci_validate.py`.

## 🏗️ Compilación y publicación

La versión está en `Cargo.toml` y en `eh3d.project.json`; cada versión tiene su entrada en [CHANGELOG.md](CHANGELOG.md). `build.bat` / `build.sh` compilan el programa, `test.bat` / `test.sh` ejecutan las pruebas y `run.bat` / `run.sh` lo ejecutan con un ejemplo. Las versiones se publican en GitHub.

**Descargas:** Con cada versión de este repositorio se publican programas ya hechos para cada sistema: Windows (64 y 32 bits) y Linux (64 bits). Cada paquete, `phoenix-laser-<versión>-<sistema>.zip` o `.tar.gz`, lleva el programa, la licencia, este README, el registro de cambios, el icono y los ficheros de ejemplo, y viene con su fichero `.sha256`; la versión también lista todos los ficheros en `SHA256SUMS` y `build-manifest.json`. Las versiones están en la página Releases del repositorio.

**Firmados y comprobables:** los paquetes de una versión se firman con la clave de versiones de EH3D, y el fichero `.sig` de cada paquete se publica a su lado (una firma OpenSSH, espacio de nombres `eh3d-release`). Comprueba una descarga antes de ejecutarla: compara su SHA-256 (`sha256sum -c phoenix-laser-<versión>-<sistema>.tar.gz.sha256`, o `Get-FileHash` en Windows) y verifica la firma con `ssh-keygen -Y verify -f allowed_signers -I eh3d-release -n eh3d-release -s <paquete>.sig < <paquete>`, donde `allowed_signers` contiene la línea `eh3d-release <tipo de clave> <clave pública de las versiones de EH3D>`.

## 📂 Estructura del repositorio

<p align="center">
  <img src="images/repository-structure.svg" alt="Estructura del repositorio EH3D-PHOENIX-LASER" width="100%">
</p>

<details>
<summary>Versión en texto del árbol</summary>

```text
EH3D-PHOENIX-LASER/
├── src/
│   ├── lib.rs                                   la biblioteca: lo que usa cada orden
│   ├── main.rs                                  la línea de comandos: engrave, calibrate, cut, vector, verify, report, convert, settings y más
│   ├── camera.rs                                la calibración de una cámara sobre la cama: lente, perspectiva y el tablero simulado
│   ├── camcli.rs                                la orden camera
│   ├── macros.rs                                las macros del usuario, que nunca encienden el láser
│   ├── calibrate.rs                             las rejillas de prueba: potencia contra avance, la escalera de foco y la rejilla de un material
│   ├── cli_args.rs                              los argumentos de la línea de comandos, el mismo fichero en cada utilidad pequeña
│   ├── grblset.rs                               los ajustes guardados de un controlador frente a la máquina
│   ├── grblport.rs                              ajustes GRBL leídos y escritos por un puerto
│   ├── grblcodes.rs                             qué significan las alarmas y errores de GRBL, en ocho idiomas
│   ├── testcli.rs                               interval, kerf, controller, explain, record, merge
│   ├── repeat.rs                                copias en rejilla de un dibujo
│   ├── nest.rs                                  colocación automática: las piezas de un dibujo en una plancha, en filas de cajas
│   ├── postproc.rs                              posprocesadores: un programa reescrito para otro firmware, solo a partir de datos
│   ├── rotary.rs                                el rotativo: un programa reproducido en un rodillo simulado en lugar del eje Y
│   ├── journal.rs                               el diario de trabajos
│   ├── dither.rs                                de los grises a los puntos: umbral, Bayer y seis formas de repartir el error
│   ├── density.rs                               la dosis que recibe cada lugar del trabajo con un programa
│   ├── materials.rs                             la biblioteca de materiales: potencia, velocidad, pasadas y tonos
│   ├── commonmat.rs                             puntos de partida de la base común de materiales, tal como los tiene
│   ├── preview.rs                               la vista previa de un G-code: movimientos, tiempo, peligros y un SVG del recorrido
│   ├── tone.rs                                  la curva de tonos de una imagen: niveles, contraste, brillo, gamma e inversión antes de los puntos
│   ├── trace.rs                                 los contornos de una imagen: umbral, marching squares y anillos simplificados, con límites
│   ├── text.rs                                  una línea de texto grabada con una fuente de trazos propia, dentro de límites
│   ├── qr.rs                                    un código QR propio, versiones 1 a 4 con corrección de errores, grabado rellenando sus módulos
│   ├── barcode.rs                               un código de barras Code 128 propio, grabado rellenando sus barras con líneas
│   ├── gcode_out.rs                             la única forma de escribir un número de G-code y la cabecera estándar
│   ├── raster.rs                                el grabado línea a línea: de puntos a movimientos, sobrerrecorrido y potencia
│   ├── safety.rs                                el límite de potencia y las reglas que mantienen el láser apagado al mostrar el trabajo
│   ├── guard.rs                                 las zonas prohibidas de la cama y los enclavamientos: lo que un programa no puede alcanzar
│   ├── server.rs                                el camino al servidor de EH3D: comprobar, enviar, seguir, parada de emergencia
│   ├── linkpane.rs                              el panel del servidor en la ventana: las casillas, el enlace y el inicio de sesión
│   ├── shot.rs                                  el modo de captura de la ventana (--shot): sus argumentos, leídos y comprobados sin pantalla
│   ├── vector.rs                                un dibujo ya leído: formas en mm, capas, límites y la geometría básica
│   ├── verify.rs                                la comprobación de un programa: su SHA-256, lo que hace y un veredicto frente a los límites de la máquina
│   ├── report.rs                                el informe que se lee antes de un trabajo, en los ocho idiomas
│   ├── flatten.rs                               curvas en tramos rectos dentro de una tolerancia (Bézier, arcos)
│   ├── frame.rs                                 el marco del trabajo (el rectángulo recorrido con el láser apagado) y las marcas de sus esquinas
│   ├── gate.rs                                  no se escribe ningún programa que la comprobación rechace
│   ├── register.rs                              dónde está el trabajo: las marcas halladas en una imagen y la cámara simulada
│   ├── svg.rs                                   el lector de SVG: un subconjunto seguro, sin scripts, imágenes ni entidades
│   ├── testfiles.rs                             la matriz de potencia contra velocidad y la prueba del eje Y, como proyectos
│   ├── testfire.rs                              los pulsos de un disparo de prueba mantenido: ninguno sale una vez soltado el botón
│   ├── dxf.rs                                   el lector de DXF: líneas, polilíneas, arcos, círculos, elipses, splines y bloques, con unidades
│   ├── eh3dfile.rs                              la rama laser de un proyecto .eh3d: guardar, importar, tomar, abrir, extraer
│   ├── projcli.rs                               el comando project de la línea de comandos
│   ├── suitewin.rs                              el menú Archivo de la ventana para un proyecto .eh3d: abrir, guardar, importar, tomar, extraer
│   ├── lbrn2.rs                                 el lector de proyectos LBRN2: capas, formas, grupos y curvas
│   ├── lbrn2_pic.rs                             las imágenes de un proyecto LBRN2: base64, PNG, límites y giro según su colocación
│   ├── picfmt.rs                                imágenes en un fichero BMP o JPEG, la orientación Exif y el recorte de una imagen
│   ├── picmore.rs                               imágenes en ficheros PBM, PGM, PPM, PAM, TGA, QOI y TIFF
│   ├── libedit.rs                               resultados y otras bibliotecas a una biblioteca
│   ├── vartext.rs                               el texto variable: un contador y las columnas de un CSV, un texto por fila
│   ├── series.rs                                las piezas de una serie: fechas, filas, nombres de fichero, cantidades y plancha
│   ├── series_cli.rs                            las series de text, qr y barcode en la línea de órdenes, y el fichero del contador
│   ├── sublayers.rs                             pasadas extra sobre una capa: ajustes propios, límites y orden del trabajo
│   ├── job.rs                                   dónde empieza el trabajo, el marco que lo muestra y el tiempo como rango
│   ├── lasermode.rs                             potencia dinámica (M4) o constante (M3), con entradas
│   ├── live.rs                                  el ajuste en vivo de potencia y velocidad, con cuatro límites (no toca ninguna máquina)
│   ├── presets.rs                               preajustes de material: asignar (copia) o vincular (sigue), con el aviso de valores no probados
│   ├── export.rs                                un dibujo escrito de nuevo como SVG o DXF sencillo
│   ├── energy.rs                                la energía de una pasada por milímetro o milímetro cuadrado, desde la potencia óptica
│   ├── offset.rs                                desplazar un contorno de lado el ancho del haz, comprobado arista a arista
│   ├── order.rs                                 el orden de los cortes: líneas sueltas unidas, lo de dentro primero, poco desplazamiento
│   ├── cut.rs                                   del dibujo al G-code: corte, puentes, rayado, pasadas y la comprobación de seguridad
│   ├── vconfig.rs                               el fichero de ajustes del trabajo vectorial: límites, máquina y cada capa
│   ├── contract.rs                              cada ajuste como lista: sección, clave, tipo, valor por defecto y si es de seguridad
│   ├── browse.rs                                la lista de ficheros de la ventana que abre un fichero
│   ├── gui.rs                                   la ventana (egui, con la característica gui): dibuja el estado y transmite lo que hace la persona
│   ├── gui/                                     la cinta (cuatro vistas), los dibujos de sus botones y las ventanas de preajustes, ajuste en vivo y diario
│   ├── panels.rs                                los paneles, espacios de trabajo y menús de la ventana como datos
│   ├── lang.rs                                  las palabras de la ventana en los ocho idiomas
│   ├── viewport.rs                              zoom y desplazamiento de la imagen, en números simples
│   ├── window.rs                                el estado de la ventana sin pantalla: imagen o dibujo, ajustes, capas, pasadas y exportación
│   ├── winshop.rs                               ventana: controlador, pasadas y resultados
│   ├── wincamera.rs                             ventana: el panel de la cámara sobre la cama, un simulador
│   ├── winpresets.rs                            ventana: el libro de preajustes y sus enlaces a las capas
│   ├── winlive.rs                               ventana: el ajuste en vivo de potencia y velocidad, con la confirmación de una subida
│   ├── winfire.rs                               ventana: el disparo de prueba, pedido, confirmado y disparado solo mientras se mantiene el botón
│   ├── winjournal.rs                            ventana: el diario de trabajos, una línea por el programa calculado
│   ├── winnest.rs                               ventana: anidado, las piezas del dibujo abierto colocadas en una plancha
│   ├── hpgl.rs                                  ficheros HP-GL como dibujos para cortar
│   ├── objects.rs                               ajustes de un solo objeto, siempre más seguros
│   ├── objwords.rs                              los códigos de los objetos en ocho idiomas
│   ├── outfile.rs                               ficheros escritos: nunca encima sin --replace
│   ├── outside.rs                               ficheros que otro ha cambiado desde entonces
│   ├── pathlist.rs                              las carpetas a las que se limitan los ficheros
│   ├── reshape.rs                               capas, tamaño y orientación de un dibujo
│   ├── userkeys.rs                              las teclas de los menús, puestas por la persona
│   ├── winobjects.rs                            ventana: los objetos de un dibujo
│   └── winwords.rs                              ventana: sus respuestas en ocho idiomas
├── tests/
│   ├── fuzz.rs                                  pruebas con semilla fija: ficheros dañados, cortes y números raros
│   ├── hostile.rs                               pruebas con ficheros hostiles de semilla fija y el límite de tiempo de una lectura
│   ├── dry_run.rs                               pruebas de --dry-run: cuenta lo mismo y no escribe nada
│   ├── laser.rs                                 pruebas de la biblioteca y la línea de comandos
│   ├── laser_tools.rs                           pruebas de las herramientas alrededor del grabado, por la línea de comandos
│   ├── readme.rs                                pruebas que ejecutan lo que prometen el README y los scripts run
│   ├── strict.rs                                pruebas de la línea de comandos: opciones y palabras que no conoce
│   ├── vector.rs                                pruebas de corte desde dibujos: órdenes, ejemplos, ficheros hostiles y la comprobación del G-code
│   ├── lbrn2.rs                                 pruebas del lector LBRN2 con proyectos escritos aquí, ficheros hostiles y fuzz
│   ├── lbrn2_more.rs                            pruebas de las imágenes LBRN2, el eje y, elipse, polígono, puentes y fuzz
│   ├── images_more.rs                           pruebas de más formatos de imagen
│   ├── raster_more.rs                           pruebas de cómo se queman las líneas de una imagen y de la dosis
│   ├── limits_more.rs                           pruebas de más límites
│   ├── series_more.rs                           pruebas de las series y el contador
│   ├── layout_more.rs                           pruebas de colocación y rotativo
│   ├── faults.rs                                pruebas de lo que rechaza la comprobación de un programa
│   ├── gate.rs                                  pruebas de la comprobación previa a escribir un programa
│   ├── grblset.rs                               pruebas de los ajustes del controlador, alarmas y errores
│   ├── testcuts.rs                              pruebas de los programas de separación y anchura del haz y del tramado
│   ├── lbrn_v1.rs                               pruebas del formato antiguo de proyectos, sus textos y las capas de un proyecto en la línea de comandos
│   ├── dxf_hatch.rs                             pruebas de los rellenos y sólidos de un DXF, con fuzz de semilla fija
│   ├── dxfdims.rs                               pruebas de las cotas de un DXF, omitidas y contadas
│   ├── vartext.rs                               pruebas del texto variable: CSV, contadores, huecos, series y fuzz
│   ├── sublayers.rs                             pruebas de las pasadas extra: orden, límites y archivos dañados con semilla fija
│   ├── lasermode.rs                             pruebas de potencia M4 y M3, comentarios y lo enviado
│   ├── joborigin.rs                             pruebas de los nueve anclajes, el marco con el láser apagado y el tiempo como rango
│   ├── livelimits.rs                            pruebas del ajuste en vivo: cuatro límites, ocho idiomas, semilla fija
│   ├── presets.rs                               pruebas de los preajustes: asignar, vincular, cambios rechazados, alternativas y una serie aleatoria
│   ├── presetbook.rs                            pruebas del libro de preajustes guardado como texto
│   ├── matrix.rs                                pruebas de los rangos de la rejilla de prueba y de su matriz
│   ├── testfiles.rs                             pruebas de los proyectos de matriz y de eje Y que escribe el programa
│   ├── samples.rs                               los lectores sobre una carpeta de muestras, cuando se indica una
│   ├── guard.rs                                 pruebas de las zonas, los enclavamientos, los techos de material, el informe y la lista de ajustes
│   ├── server_cli.rs                            el comando server contra un doble del plugin láser
│   ├── shopfloor.rs                             pruebas de perforado, bibliotecas y controlador
│   ├── window_cli.rs                            pruebas de que una compilación sin la característica gui sigue siendo solo línea de comandos
│   ├── dockwindow.rs                            pruebas del modelo de la ventana: capas de un proyecto, informe, enclavamientos, disposición y materiales
│   ├── eh3dfile.rs                              pruebas de la rama del proyecto: ida y vuelta, otras ramas, copias desactualizadas, ficheros dañados
│   ├── suitewindow.rs                           pruebas del menú de proyecto de la ventana, sin pantalla
│   ├── reqs.rs                                  pruebas del registro de requisitos
│   ├── more.rs                                  el G-code releído, los números y la rejilla
│   ├── more2.rs                                 el grabado en el borde de cada valor
│   ├── rapid_power.rs                           ningún movimiento rápido con potencia puesta
│   ├── camera_bed.rs                            la calibración de la cámara con imágenes simuladas
│   ├── macros.rs                                lo que puede decir una macro y el tema para gafas naranjas
│   ├── section4.rs                              los límites y enclavamientos frente a lo que se enviaría
│   ├── winpanes.rs                              preajustes, ajuste en vivo y diario de la ventana, sin pantalla
│   ├── outputs.rs                               pruebas del aire asistido, los posprocesadores y las piezas metidas en agujeros
│   ├── corpus_variants.rs                       copias dañadas de un fichero pequeño
│   ├── drawn_text.rs                            el texto de dibujos SVG y DXF
│   ├── files_and_drawings.rs                    lo que no se puede perder ni leer mal
│   ├── gcode_edge_cases.rs                      programas que la comprobación no debe aprobar
│   ├── gcode_modes.rs                           cada programa fija antes sus modos
│   ├── generated_gcode.rs                       el G-code escrito, releído en estricto
│   ├── grblport.rs                              ajustes del controlador por un puerto
│   ├── hpgl.rs                                  ficheros de trazado HP-GL
│   ├── journal.rs                               el diario de los trabajos
│   ├── json_cli.rs                              las listas --json de un dibujo
│   ├── nest.rs                                  anidado de piezas en una plancha
│   ├── object_identity.rs                       cada objeto de un dibujo mantiene su identidad
│   ├── object_overrides.rs                      ajustes de un objeto nunca menos seguros
│   ├── objwords.rs                              los códigos explicados en ocho idiomas
│   ├── outline.rs                               el contorno alrededor de las formas
│   ├── picformats.rs                            imágenes BMP y JPEG
│   ├── picture_options.rs                       recorte, tono y tramado de una imagen
│   ├── private_corpus.rs                        muestras privadas, omitidas sin ellas
│   ├── progressive_jpeg.rs                      imágenes JPEG progresivas
│   ├── repeat.rs                                copias de un dibujo en cuadrícula
│   ├── reshape_cli.rs                           capas, tamaño y giro desde la línea de órdenes
│   ├── rotary.rs                                el rotativo en un rodillo simulado
│   ├── safe_output.rs                           salidas nunca sobre la entrada ni a medias
│   ├── send_checks.rs                           lo que se avisa antes de enviar
│   ├── split.rs                                 un dibujo dividido en zonas
│   ├── stroke_font.rs                           cada carácter de la fuente de trazos
│   ├── svg_css.rs                               las reglas de estilo de un SVG
│   ├── window_paths.rs                          la ventana respeta las carpetas permitidas
│   ├── winnest.rs                               anidado en la ventana
│   └── winobjects.rs                            los objetos en la ventana
├── examples/
│   ├── gradient.pgm                             una muestra para probar el programa
│   ├── plate.svg                                una placa con un agujero y un panel para grabar (SVG)
│   ├── plate.dxf                                la misma placa como DXF
│   ├── plate.cfg                                los ajustes de sus capas: potencia, velocidad, pasadas, ancho del haz, puentes y rayado
│   ├── materials.cfg                            una biblioteca de materiales: abedul y pizarra, corte, grabado y fotografías
│   ├── safety.cfg                               zonas prohibidas y enclavamientos para probar con verify
│   ├── materials-starter.cfg                    una biblioteca inicial de materiales, todos marcados como no verificados
│   └── lbrn2_survey.rs                          lee todos los ficheros LBRN2 de una carpeta y dice qué se lee y qué no
├── docs/
│   ├── architecture.json                        datos de la imagen de Arquitectura
│   ├── NOT_YET.md                               buenas ideas fuera de esta versión, con el porqué y el cuándo
│   ├── REQUIREMENTS.md                          el registro de requisitos: estado, evidencia y la prueba de cada uno
│   ├── SCOPE.md                                 para qué sirve, qué no hará y qué no decide nunca
│   ├── STATUS.md                                qué existe, qué falta y qué sigue abierto
│   ├── THREAT_MODEL.md                          el modelo de amenazas: qué se protege y de qué no se fía
│   ├── structure.json                           datos de la imagen de Estructura
│   ├── vector-settings.md                       el fichero de ajustes del trabajo vectorial, clave por clave
│   ├── materials.md                             la biblioteca de materiales, clave por clave
│   ├── eh3d-project.md                          el proyecto .eh3d y la rama laser
│   └── lbrn2.md                                 qué lee el lector LBRN2, qué deja fuera y cómo se midió
├── tools/                                       comprobación del CI y del README y herramientas de imágenes
├── images/                                      banner, imágenes del README y capturas de la ventana
├── .github/                                     flujos de CI y de publicación, plantillas de issues y pull requests
├── eh3d.project.json                            manifiesto: versión, rol, madurez y comando de compilación
├── Cargo.toml Cargo.lock                        el workspace y sus dependencias fijadas
├── rust-toolchain.toml                          la toolchain de Rust fijada
├── CHANGELOG.md                                 qué cambió en cada versión
├── AGENTS.md                                    las reglas para quien cambie el repositorio
├── SECURITY.md SUPPORT.md                       cómo informar de una vulnerabilidad y dónde preguntar
└── CONTRIBUTING.md CODE_OF_CONDUCT.md LICENSE   cómo contribuir, el código de conducta y la licencia
```

</details>

## 🗺️ Hoja de ruta y límites conocidos

**Límites conocidos hoy**

* No se ha probado en una máquina ni con una colección de ficheros reales: no se ha quemado nada, las comprobaciones leen el programa como texto y el servidor es un doble.
* El lector de proyectos LBRN2 se midió con doce proyectos reales de un fabricante de láseres y con nada más: las imágenes dentro de un proyecto, las formas de un tipo que no estaba entre ellos, la orientación del eje y y la esquina redondeada de un rectángulo no están confirmadas.
* Un dibujo se lee en un subconjunto seguro (sin `use` de otro fichero, texto, degradados ni estilos con selectores; sin rayados, texto ni cotas en un DXF); un contorno más estrecho que el haz no se corta y el programa lo dice; el láser es el de un controlador GRBL con `M4`/`M3`.
* El código QR y el código de barras los vuelven a leer lectores del propio programa; ningún escáner ha leído un símbolo quemado, y la ventana no la ha visto una persona en una pantalla.
* Los enlaces de preajustes se guardan en un libro de preajustes, no dentro del fichero de ajustes ni del proyecto. El ajuste en vivo de la ventana llega a un trabajo en marcha solo a través del servidor (`laser/adjust`, apagado de serie en el servidor, probado solo con el doble). La rejilla de la ventana no se guarda en el proyecto.

**Siguiente**

* Una primera prueba en un láser y un material reales, con una persona en la máquina y la parada de emergencia al alcance.
* Mantener constante la potencia en las esquinas de un corte.
* Ver la ventana en una pantalla y terminarla.
* Probarlo con dibujos reales y con los demás programas de la suite.
* Las ideas dejadas fuera a propósito están en [Todavía no](docs/NOT_YET.md).

## 🌍 Idiomas

El README y los textos existen en inglés, español, francés, italiano, alemán, chino, japonés y portugués de Portugal.

## 🔗 Proyectos relacionados

* [EH3D-COMMON](https://github.com/JuanenRac/EH3D-COMMON): los crates compartidos, entre ellos el lector de imágenes
* [EH3D-STENCILCAM](https://github.com/JuanenRac/EH3D-STENCILCAM): las plantillas de pasta de soldadura
* [EH3D-CAM-DEBUGGER](https://github.com/JuanenRac/EH3D-CAM-DEBUGGER): la revisión del G-code antes de llegar a una máquina
* [EH3D-TOOL-MANAGER](https://github.com/JuanenRac/EH3D-TOOL-MANAGER): el almacén de herramientas que comparten los programas CAM
* [EH3D-MOTIONCNC](https://github.com/JuanenRac/EH3D-PHOENIX-CNC): el programa de control de máquina
* [EH3D-SUITE-LAUNCHER](https://github.com/JuanenRac/EH3D-SUITE-LAUNCHER): el centro que encuentra y arranca los programas de la suite

## 📚 Documentación

* [Registro de cambios](CHANGELOG.md)
* [Alcance](docs/SCOPE.md): para qué sirve el programa, qué no hará y qué no decide nunca.
* [Requisitos](docs/REQUIREMENTS.md): el registro de capacidades, el estado de cada una y la prueba que la muestra.
* [Estado](docs/STATUS.md): qué existe, qué falta y qué sigue abierto.
* [Modelo de amenazas](docs/THREAT_MODEL.md): qué protege el programa, de qué no se fía y qué queda abierto.
* [Todavía no](docs/NOT_YET.md): buenas ideas que quedan fuera de esta versión.
* [Reglas para cambiar el repositorio](AGENTS.md): las reglas para quien cambie el repositorio.
* [Datos de arquitectura y estructura](docs/architecture.json): los datos con los que se dibujan las dos imágenes.
* [Ajustes del trabajo vectorial](docs/vector-settings.md): cada clave del fichero de ajustes con su valor por defecto y su rango.
* [La biblioteca de materiales](docs/materials.md): cada clave de un material y cómo se aplica un material

## 🤝 Contribuir y comunidad

* Antes de una pull request ejecute `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` y `python -I tools/ci_validate.py`: todo debe pasar. Véanse [CONTRIBUTING.md](CONTRIBUTING.md) y el [código de conducta](CODE_OF_CONDUCT.md).
* El README existe en ocho idiomas: un cambio de texto se hace en los ocho ficheros, y las dos imágenes se dibujan desde `docs/architecture.json` y `docs/structure.json` con `tools/make_architecture.py` y `tools/make_structure.py`.
* Informe de una vulnerabilidad en privado: [SECURITY.md](SECURITY.md). Preguntas, ideas e informes: electrohobby3d@gmail.com ([SUPPORT.md](SUPPORT.md)).

## 👤 AUTOR

**JuanenRac (Electro Hobby 3D)** · electrohobby3d@gmail.com

## 📜 LICENCIA

Software: GPL-3.0-or-later. Véase [LICENSE](LICENSE). Los diseños de hardware de la suite usan CERN OHL-S.
