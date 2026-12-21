//! Labs › Meeting research strings: the Labs card, Meetings settings rows,
//! the research card on the recording capsule, and saved research in a
//! meeting's detail.

/// Columns: Polish, Chinese (Simplified), Japanese, German, Spanish, Ukrainian.
#[rustfmt::skip]
pub(super) const TRANSLATIONS: &[(&str, [&str; 6])] = &[
    ("Meeting research", ["Badanie spotkań", "会议研究", "会議リサーチ", "Meeting-Recherche", "Investigación de reuniones", "Дослідження зустрічей"]),
    ("During a meeting, a spoken phrase or the research shortcut asks your running OpenCode agent a read-only research question, shows the answer on a card beside the recording capsule, and lets you Save it to the meeting", ["Podczas spotkania wypowiedziana fraza lub skrót badania zadaje uruchomionemu agentowi OpenCode pytanie badawcze tylko do odczytu, pokazuje odpowiedź na karcie obok kapsuły nagrywania i pozwala zapisać ją w spotkaniu", "在会议中，说出一句语音短语或按下研究快捷键，即可向正在运行的 OpenCode 智能体提出只读研究问题，在录制胶囊旁的卡片上查看回答，并将其保存到会议中", "会議中に音声フレーズを言うかリサーチショートカットを押すと、実行中の OpenCode エージェントに読み取り専用のリサーチ質問を尋ね、録音カプセルの横のカードに回答を表示して、会議に保存できます", "Während einer Besprechung stellt eine gesprochene Phrase oder das Recherche-Kürzel deinem laufenden OpenCode-Agenten eine schreibgeschützte Recherchefrage, zeigt die Antwort auf einer Karte neben der Aufnahme-Kapsel und lässt dich sie in der Besprechung speichern", "Durante una reunión, una frase hablada o el atajo de investigación hace una pregunta de investigación de solo lectura a tu agente OpenCode en ejecución, muestra la respuesta en una tarjeta junto a la cápsula de grabación y te permite guardarla en la reunión", "Під час зустрічі вимовлена фраза або комбінація клавіш дослідження ставить запитання для дослідження лише для читання запущеному агенту OpenCode, показує відповідь на картці поруч із капсулою запису й дозволяє зберегти її у зустрічі"]),
    ("Research", ["Badanie", "研究", "リサーチ", "Recherche", "Investigación", "Дослідження"]),
    ("Sources", ["Źródła", "来源", "出典", "Quellen", "Fuentes", "Джерела"]),
    ("Open {} in browser", ["Otwórz {} w przeglądarce", "在浏览器中打开{}", "{} をブラウザで開く", "{} im Browser öffnen", "Abrir {} en el navegador", "Відкрити {} у браузері"]),
    ("Research workspace", ["Obszar roboczy badania", "研究工作区", "リサーチ作業領域", "Recherche-Arbeitsbereich", "Espacio de trabajo de investigación", "Робоча область дослідження"]),
    ("Choose research workspace: {}", ["Wybierz obszar roboczy badania: {}", "选择研究工作区：{}", "リサーチ作業領域を選択: {}", "Recherche-Arbeitsbereich wählen: {}", "Elegir espacio de trabajo de investigación: {}", "Вибрати робочу область дослідження: {}"]),
    ("Research model", ["Model badania", "研究模型", "リサーチモデル", "Recherchemodell", "Modelo de investigación", "Модель дослідження"]),
    ("Follows your most recently active OpenCode workspace when unset", ["Gdy nie ustawiono, podąża za ostatnio aktywnym obszarem roboczym OpenCode", "未设置时跟随最近活跃的 OpenCode 工作区", "未設定のときは最近使った OpenCode の作業領域に従います", "Folgt ohne Auswahl dem zuletzt aktiven OpenCode-Arbeitsbereich", "Si no se elige, sigue el espacio de trabajo de OpenCode activo más recientemente", "Якщо не вибрано, слідує за останньою активною робочою областю OpenCode"]),
    ("Choose folder…", ["Wybierz folder…", "选择文件夹…", "フォルダを選択…", "Ordner wählen…", "Elegir carpeta…", "Вибрати папку…"]),
    ("Research models show once Hex connects to OpenCode.", ["Modele badania pojawią się, gdy Hex połączy się z OpenCode.", "Hex 连接到 OpenCode 后将显示研究模型。", "Hex が OpenCode に接続するとリサーチモデルが表示されます。", "Recherchemodelle zeigen sich, sobald Hex sich mit OpenCode verbindet.", "Los modelos de investigación aparecen cuando Hex se conecta a OpenCode.", "Моделі дослідження з'являться, коли Hex підключиться до OpenCode."]),
    ("Start OpenCode to choose a research model. Hex keeps the saved one.", ["Uruchom OpenCode, aby wybrać model badania. Hex zachowa zapisany.", "启动 OpenCode 以选择研究模型。Hex 会保留已保存的模型。", "OpenCode を起動してリサーチモデルを選択してください。保存済みのモデルは保持されます。", "Starte OpenCode, um ein Recherchemodell zu wählen. Hex behält das gespeicherte.", "Inicia OpenCode para elegir un modelo de investigación. Hex conserva el guardado.", "Запустіть OpenCode, щоб вибрати модель дослідження. Hex збереже вибрану."]),
    ("Research phrase", ["Fraza badania", "研究短语", "リサーチフレーズ", "Recherche-Phrase", "Frase de investigación", "Фраза дослідження"]),
    ("Say this on your microphone during a meeting to start research", ["Powiedz to do mikrofonu podczas spotkania, aby rozpocząć badanie", "在会议期间对着麦克风说出此短语即可开始研究", "会議中にマイクに向かってこのフレーズを言うとリサーチが始まります", "Sprich dies während eines Meetings ins Mikrofon, um eine Recherche zu starten", "Di esto por el micrófono durante una reunión para iniciar una investigación", "Вимовте це в мікрофон під час зустрічі, щоб почати дослідження"]),
    ("Start research during a recording", ["Rozpocznij badanie podczas nagrywania", "在录制期间开始研究", "録音中にリサーチを開始", "Während einer Aufnahme eine Recherche starten", "Iniciar una investigación durante una grabación", "Почати дослідження під час запису"]),
    ("Checking the meeting and workspace…", ["Sprawdzanie spotkania i obszaru roboczego…", "正在检查会议和工作区…", "会議とワークスペースを確認中…", "Meeting und Arbeitsbereich werden geprüft…", "Revisando la reunión y el espacio de trabajo…", "Перевіряю зустріч і робочий простір…"]),
    ("Reading the workspace…", ["Czytanie obszaru roboczego…", "正在读取工作区…", "ワークスペースを読んでいます…", "Arbeitsbereich wird gelesen…", "Leyendo el espacio de trabajo…", "Читаю робочий простір…"]),
    ("Searching the workspace…", ["Przeszukiwanie obszaru roboczego…", "正在搜索工作区…", "ワークスペースを検索しています…", "Arbeitsbereich wird durchsucht…", "Buscando en el espacio de trabajo…", "Шукаю в робочому просторі…"]),
    ("Searching the web…", ["Przeszukiwanie sieci…", "正在搜索网页…", "ウェブを検索しています…", "Web wird durchsucht…", "Buscando en la web…", "Шукаю в інтернеті…"]),
    ("Reading the web…", ["Czytanie stron w sieci…", "正在读取网页…", "ウェブページを読んでいます…", "Webseite wird gelesen…", "Leyendo la web…", "Читаю вебсторінку…"]),
    ("Writing the answer…", ["Pisanie odpowiedzi…", "正在撰写回答…", "回答を作成しています…", "Antwort wird geschrieben…", "Escribiendo la respuesta…", "Пишу відповідь…"]),
    ("Researching…", ["Badanie…", "正在研究…", "リサーチ中…", "Recherche läuft…", "Investigando…", "Досліджую…"]),
    ("OpenCode isn't running. Open it, then say your phrase or press your shortcut again to retry.", ["OpenCode nie jest uruchomiony. Otwórz go, a następnie wypowiedz frazę lub ponownie naciśnij skrót, aby spróbować ponownie.", "OpenCode 未运行。请打开它，然后说出您的短语或再次按下快捷键以重试。", "OpenCode が実行されていません。OpenCode を開いてから、フレーズを話すか、ショートカットをもう一度押して再試行してください。", "OpenCode läuft nicht. Öffne es und sag dann deine Phrase oder drücke dein Tastenkürzel erneut, um es noch einmal zu versuchen.", "OpenCode no se está ejecutando. Ábrelo y di tu frase o pulsa tu atajo de nuevo para reintentar.", "OpenCode не запущено. Відкрийте його, а потім вимовте фразу або знову натисніть комбінацію клавіш, щоб повторити спробу."]),
    ("OpenCode is out of date. Update it, then say your phrase or press your shortcut again to retry.", ["OpenCode jest nieaktualny. Zaktualizuj go, a następnie wypowiedz frazę lub ponownie naciśnij skrót, aby spróbować ponownie.", "OpenCode 已过时。请更新它，然后说出您的短语或再次按下快捷键以重试。", "OpenCode が古くなっています。更新してから、フレーズを話すか、ショートカットをもう一度押して再試行してください。", "OpenCode ist veraltet. Aktualisiere es und sag dann deine Phrase oder drücke dein Tastenkürzel erneut, um es noch einmal zu versuchen.", "OpenCode está desactualizado. Actualízalo y di tu frase o pulsa tu atajo de nuevo para reintentar.", "OpenCode застарів. Оновіть його, а потім вимовте фразу або знову натисніть комбінацію клавіш, щоб повторити спробу."]),
    ("Couldn't start the research session. Say your phrase or press your shortcut again to retry.", ["Nie udało się rozpocząć sesji badania. Wypowiedz frazę lub ponownie naciśnij skrót, aby spróbować ponownie.", "无法启动研究会话。请说出您的短语或再次按下快捷键以重试。", "リサーチセッションを開始できませんでした。フレーズを話すか、ショートカットをもう一度押して再試行してください。", "Die Recherche-Sitzung konnte nicht gestartet werden. Sag deine Phrase oder drücke dein Tastenkürzel erneut, um es noch einmal zu versuchen.", "No se pudo iniciar la sesión de investigación. Di tu frase o pulsa tu atajo de nuevo para reintentar.", "Не вдалося запустити сеанс дослідження. Вимовте фразу або знову натисніть комбінацію клавіш, щоб повторити спробу."]),
    ("The research request failed. Say your phrase or press your shortcut again to retry.", ["Żądanie badania nie powiodło się. Wypowiedz frazę lub ponownie naciśnij skrót, aby spróbować ponownie.", "研究请求失败。请说出您的短语或再次按下快捷键以重试。", "リサーチリクエストに失敗しました。フレーズを話すか、ショートカットをもう一度押して再試行してください。", "Die Rechercheanfrage ist fehlgeschlagen. Sag deine Phrase oder drücke dein Tastenkürzel erneut, um es noch einmal zu versuchen.", "La solicitud de investigación falló. Di tu frase o pulsa tu atajo de nuevo para reintentar.", "Не вдалося виконати запит дослідження. Вимовте фразу або знову натисніть комбінацію клавіш, щоб повторити спробу."]),
    ("Hex couldn't open the research workspace. Check the folder in Meetings settings, then say your phrase or press your shortcut again to retry.", ["Hex nie mógł otworzyć obszaru roboczego badania. Sprawdź folder w ustawieniach Spotkań, a następnie wypowiedz frazę lub ponownie naciśnij skrót, aby spróbować ponownie.", "Hex 无法打开研究工作区。请在会议设置中检查文件夹，然后说出您的短语或再次按下快捷键以重试。", "Hex はリサーチ作業領域を開けませんでした。会議の設定でフォルダを確認してから、フレーズを話すか、ショートカットをもう一度押して再試行してください。", "Hex konnte den Recherche-Arbeitsbereich nicht öffnen. Prüfe den Ordner in den Besprechungseinstellungen und sag dann deine Phrase oder drücke dein Tastenkürzel erneut, um es noch einmal zu versuchen.", "Hex no pudo abrir el espacio de trabajo de investigación. Revisa la carpeta en los ajustes de Reuniones y di tu frase o pulsa tu atajo de nuevo para reintentar.", "Hex не вдалося відкрити робочу область дослідження. Перевірте папку в налаштуваннях зустрічей, а потім вимовте фразу або знову натисніть комбінацію клавіш, щоб повторити спробу."]),
    ("The research model couldn't answer. Say your phrase or press your shortcut again to retry.", ["Model badania nie mógł odpowiedzieć. Wypowiedz frazę lub ponownie naciśnij skrót, aby spróbować ponownie.", "研究模型无法回答。请说出您的短语或再次按下快捷键以重试。", "リサーチモデルが回答できませんでした。フレーズを話すか、ショートカットをもう一度押して再試行してください。", "Das Recherchemodell konnte nicht antworten. Sag deine Phrase oder drücke dein Tastenkürzel erneut, um es noch einmal zu versuchen.", "El modelo de investigación no pudo responder. Di tu frase o pulsa tu atajo de nuevo para reintentar.", "Модель дослідження не змогла відповісти. Вимовте фразу або знову натисніть комбінацію клавіш, щоб повторити спробу."]),
    ("The research agent returned no answer. Say your phrase or press your shortcut again to retry.", ["Agent badania nie zwrócił odpowiedzi. Wypowiedz frazę lub ponownie naciśnij skrót, aby spróbować ponownie.", "研究智能体没有返回回答。请说出您的短语或再次按下快捷键以重试。", "リサーチエージェントが回答を返しませんでした。フレーズを話すか、ショートカットをもう一度押して再試行してください。", "Der Recherche-Agent hat keine Antwort geliefert. Sag deine Phrase oder drücke dein Tastenkürzel erneut, um es noch einmal zu versuchen.", "El agente de investigación no devolvió una respuesta. Di tu frase o pulsa tu atajo de nuevo para reintentar.", "Агент дослідження не повернув відповіді. Вимовте фразу або знову натисніть комбінацію клавіш, щоб повторити спробу."]),
    ("Research took too long and stopped. Say your phrase or press your shortcut again to retry.", ["Badanie trwało zbyt długo i zostało zatrzymane. Wypowiedz frazę lub ponownie naciśnij skrót, aby spróbować ponownie.", "研究耗时过长，已停止。请说出您的短语或再次按下快捷键以重试。", "リサーチに時間がかかりすぎたため停止しました。フレーズを話すか、ショートカットをもう一度押して再試行してください。", "Die Recherche hat zu lange gedauert und wurde beendet. Sag deine Phrase oder drücke dein Tastenkürzel erneut, um es noch einmal zu versuchen.", "La investigación tardó demasiado y se detuvo. Di tu frase o pulsa tu atajo de nuevo para reintentar.", "Дослідження тривало занадто довго й було зупинено. Вимовте фразу або знову натисніть комбінацію клавіш, щоб повторити спробу."]),
    ("The research session disappeared. Say your phrase or press your shortcut again to retry.", ["Sesja badania zniknęła. Wypowiedz frazę lub ponownie naciśnij skrót, aby spróbować ponownie.", "研究会话已消失。请说出您的短语或再次按下快捷键以重试。", "リサーチセッションがなくなりました。フレーズを話すか、ショートカットをもう一度押して再試行してください。", "Die Recherche-Sitzung ist verschwunden. Sag deine Phrase oder drücke dein Tastenkürzel erneut, um es noch einmal zu versuchen.", "La sesión de investigación desapareció. Di tu frase o pulsa tu atajo de nuevo para reintentar.", "Сеанс дослідження зник. Вимовте фразу або знову натисніть комбінацію клавіш, щоб повторити спробу."]),
    ("Hex couldn't confirm the research session is read-only, so it stopped. Say your phrase or press your shortcut again to retry.", ["Hex nie mógł potwierdzić, że sesja badania jest tylko do odczytu, więc ją zatrzymał. Wypowiedz frazę lub ponownie naciśnij skrót, aby spróbować ponownie.", "Hex 无法确认研究会话为只读，因此已停止。请说出您的短语或再次按下快捷键以重试。", "Hex はリサーチセッションが読み取り専用であることを確認できなかったため停止しました。フレーズを話すか、ショートカットをもう一度押して再試行してください。", "Hex konnte nicht bestätigen, dass die Recherche-Sitzung schreibgeschützt ist, und hat sie beendet. Sag deine Phrase oder drücke dein Tastenkürzel erneut, um es noch einmal zu versuchen.", "Hex no pudo confirmar que la sesión de investigación sea de solo lectura, así que la detuvo. Di tu frase o pulsa tu atajo de nuevo para reintentar.", "Hex не вдалося підтвердити, що сеанс дослідження доступний лише для читання, тому його зупинено. Вимовте фразу або знову натисніть комбінацію клавіш, щоб повторити спробу."]),
    ("Research was cancelled. Say your phrase or press your shortcut again to start over.", ["Badanie zostało anulowane. Wypowiedz frazę lub ponownie naciśnij skrót, aby rozpocząć od nowa.", "研究已取消。请说出您的短语或再次按下快捷键以重新开始。", "リサーチはキャンセルされました。フレーズを話すか、ショートカットをもう一度押して最初からやり直してください。", "Die Recherche wurde abgebrochen. Sag deine Phrase oder drücke dein Tastenkürzel erneut, um von vorn zu beginnen.", "La investigación se canceló. Di tu frase o pulsa tu atajo de nuevo para empezar de nuevo.", "Дослідження скасовано. Вимовте фразу або знову натисніть комбінацію клавіш, щоб почати заново."]),
    ("Couldn't save the research to this meeting. Try again.", ["Nie udało się zapisać badania w tym spotkaniu. Spróbuj ponownie.", "无法将研究保存到本会议。请重试。", "この会議にリサーチを保存できませんでした。もう一度お試しください。", "Die Recherche konnte nicht in dieser Besprechung gespeichert werden. Versuche es erneut.", "No se pudo guardar la investigación en esta reunión. Inténtalo de nuevo.", "Не вдалося зберегти дослідження в цій зустрічі. Спробуйте ще раз."]),
    ("Uses this folder instead of the active OpenCode workspace", ["Używa tego folderu zamiast aktywnego obszaru roboczego OpenCode", "使用此文件夹而不是活跃的 OpenCode 工作区", "アクティブな OpenCode ワークスペースの代わりにこのフォルダを使います", "Verwendet diesen Ordner statt des aktiven OpenCode-Arbeitsbereichs", "Usa esta carpeta en lugar del espacio de trabajo activo de OpenCode", "Використовує цю папку замість активної робочої області OpenCode"]),
    ("Clear research workspace", ["Wyczyść obszar roboczy badania", "清除研究工作区", "リサーチ作業領域をクリア", "Recherche-Arbeitsbereich leeren", "Borrar espacio de trabajo de investigación", "Очистити робочу область дослідження"]),
    ("No question recorded", ["Nie zapisano pytania", "未记录问题", "質問は記録されていません", "Keine Frage aufgezeichnet", "No se registró ninguna pregunta", "Запитання не записано"]),
    ("Open {title} from {service} in browser", ["Otwórz {title} z {service} w przeglądarce", "在浏览器中打开来自 {service} 的 {title}", "{service} の {title} をブラウザで開く", "{title} von {service} im Browser öffnen", "Abrir {title} de {service} en el navegador", "Відкрити {title} з {service} у браузері"]),
    ("Answer ready", ["Odpowiedź gotowa", "回答已就绪", "回答の準備ができました", "Antwort bereit", "Respuesta lista", "Відповідь готова"]),
    ("Question: {}", ["Pytanie: {}", "问题：{}", "質問: {}", "Frage: {}", "Pregunta: {}", "Запитання: {}"]),
];

pub(super) const FRENCH: &[(&str, &str)] = &[
    ("Meeting research", "Recherche sur les réunions"),
    (
        "During a meeting, a spoken phrase or the research shortcut asks your running OpenCode agent a read-only research question, shows the answer on a card beside the recording capsule, and lets you Save it to the meeting",
        "Pendant une réunion, une phrase parlée ou le raccourci de recherche pose une question de recherche en lecture seule à ton agent OpenCode en cours d’exécution, montre la réponse sur une carte à côté de la capsule d’enregistrement et te permet de l’enregistrer dans la réunion",
    ),
    ("Research", "Recherche"),
    ("Sources", "Sources"),
    ("Open {} in browser", "Ouvrir {} dans le navigateur"),
    ("Research workspace", "Espace de travail de recherche"),
    (
        "Choose research workspace: {}",
        "Choisir l’espace de travail de recherche : {}",
    ),
    ("Research model", "Modèle de recherche"),
    (
        "Follows your most recently active OpenCode workspace when unset",
        "Suit votre espace de travail OpenCode le plus récemment actif si aucun n’est choisi",
    ),
    ("Choose folder…", "Choisir un dossier…"),
    (
        "Research models show once Hex connects to OpenCode.",
        "Les modèles de recherche apparaissent une fois Hex connecté à OpenCode.",
    ),
    (
        "Start OpenCode to choose a research model. Hex keeps the saved one.",
        "Lance OpenCode pour choisir un modèle de recherche. Hex conserve celui enregistré.",
    ),
    ("Research phrase", "Phrase de recherche"),
    (
        "Say this on your microphone during a meeting to start research",
        "Dis cette phrase dans le micro pendant une réunion pour lancer une recherche",
    ),
    (
        "Start research during a recording",
        "Lancer une recherche pendant un enregistrement",
    ),
    (
        "Checking the meeting and workspace…",
        "Vérification de la réunion et de l’espace de travail…",
    ),
    ("Reading the workspace…", "Lecture de l’espace de travail…"),
    (
        "Searching the workspace…",
        "Recherche dans l’espace de travail…",
    ),
    ("Searching the web…", "Recherche sur le Web…"),
    ("Reading the web…", "Lecture de la page Web…"),
    ("Writing the answer…", "Rédaction de la réponse…"),
    ("Researching…", "Recherche en cours…"),
    (
        "OpenCode isn't running. Open it, then say your phrase or press your shortcut again to retry.",
        "OpenCode n’est pas en cours d’exécution. Ouvre-le, puis dis ta phrase ou appuie à nouveau sur ton raccourci pour réessayer.",
    ),
    (
        "OpenCode is out of date. Update it, then say your phrase or press your shortcut again to retry.",
        "OpenCode n’est plus à jour. Mets-le à jour, puis dis ta phrase ou appuie à nouveau sur ton raccourci pour réessayer.",
    ),
    (
        "Couldn't start the research session. Say your phrase or press your shortcut again to retry.",
        "Impossible de démarrer la session de recherche. Dis ta phrase ou appuie à nouveau sur ton raccourci pour réessayer.",
    ),
    (
        "The research request failed. Say your phrase or press your shortcut again to retry.",
        "La demande de recherche a échoué. Dis ta phrase ou appuie à nouveau sur ton raccourci pour réessayer.",
    ),
    (
        "Hex couldn't open the research workspace. Check the folder in Meetings settings, then say your phrase or press your shortcut again to retry.",
        "Hex n’a pas pu ouvrir l’espace de travail de recherche. Vérifie le dossier dans les réglages de Réunions, puis dis ta phrase ou appuie à nouveau sur ton raccourci pour réessayer.",
    ),
    (
        "The research model couldn't answer. Say your phrase or press your shortcut again to retry.",
        "Le modèle de recherche n’a pas pu répondre. Dis ta phrase ou appuie à nouveau sur ton raccourci pour réessayer.",
    ),
    (
        "The research agent returned no answer. Say your phrase or press your shortcut again to retry.",
        "L’agent de recherche n’a renvoyé aucune réponse. Dis ta phrase ou appuie à nouveau sur ton raccourci pour réessayer.",
    ),
    (
        "Research took too long and stopped. Say your phrase or press your shortcut again to retry.",
        "La recherche a pris trop de temps et s’est arrêtée. Dis ta phrase ou appuie à nouveau sur ton raccourci pour réessayer.",
    ),
    (
        "The research session disappeared. Say your phrase or press your shortcut again to retry.",
        "La session de recherche a disparu. Dis ta phrase ou appuie à nouveau sur ton raccourci pour réessayer.",
    ),
    (
        "Hex couldn't confirm the research session is read-only, so it stopped. Say your phrase or press your shortcut again to retry.",
        "Hex n’a pas pu confirmer que la session de recherche est en lecture seule et l’a arrêtée. Dis ta phrase ou appuie à nouveau sur ton raccourci pour réessayer.",
    ),
    (
        "Research was cancelled. Say your phrase or press your shortcut again to start over.",
        "La recherche a été annulée. Dis ta phrase ou appuie à nouveau sur ton raccourci pour recommencer.",
    ),
    (
        "Couldn't save the research to this meeting. Try again.",
        "Impossible d’enregistrer la recherche dans cette réunion. Réessaie.",
    ),
    (
        "Uses this folder instead of the active OpenCode workspace",
        "Utilise ce dossier à la place de l’espace de travail OpenCode actif",
    ),
    (
        "Clear research workspace",
        "Effacer l’espace de travail de recherche",
    ),
    ("No question recorded", "Aucune question enregistrée"),
    (
        "Open {title} from {service} in browser",
        "Ouvrir {title} depuis {service} dans le navigateur",
    ),
    ("Answer ready", "Réponse prête"),
    ("Question: {}", "Question : {}"),
];

pub(super) const PORTUGUESE: &[(&str, &str)] = &[
    ("Meeting research", "Pesquisa em reuniões"),
    (
        "During a meeting, a spoken phrase or the research shortcut asks your running OpenCode agent a read-only research question, shows the answer on a card beside the recording capsule, and lets you Save it to the meeting",
        "Durante uma reunião, uma frase falada ou o atalho de pesquisa faz uma pergunta de pesquisa somente leitura ao seu agente OpenCode em execução, mostra a resposta em um cartão ao lado da cápsula de gravação e permite salvá-la na reunião",
    ),
    ("Research", "Pesquisa"),
    ("Sources", "Fontes"),
    ("Open {} in browser", "Abrir {} no navegador"),
    ("Research workspace", "Área de trabalho de pesquisa"),
    (
        "Choose research workspace: {}",
        "Escolher área de trabalho de pesquisa: {}",
    ),
    ("Research model", "Modelo de pesquisa"),
    (
        "Follows your most recently active OpenCode workspace when unset",
        "Quando não definida, segue a área de trabalho do OpenCode ativa mais recentemente",
    ),
    ("Choose folder…", "Escolher pasta…"),
    (
        "Research models show once Hex connects to OpenCode.",
        "Os modelos de pesquisa aparecem quando o Hex se conecta ao OpenCode.",
    ),
    (
        "Start OpenCode to choose a research model. Hex keeps the saved one.",
        "Inicie o OpenCode para escolher um modelo de pesquisa. O Hex mantém o modelo salvo.",
    ),
    ("Research phrase", "Frase de pesquisa"),
    (
        "Say this on your microphone during a meeting to start research",
        "Diga isto no microfone durante uma reunião para iniciar uma pesquisa",
    ),
    (
        "Start research during a recording",
        "Iniciar uma pesquisa durante uma gravação",
    ),
    (
        "Checking the meeting and workspace…",
        "Verificando a reunião e a área de trabalho…",
    ),
    ("Reading the workspace…", "Lendo a área de trabalho…"),
    (
        "Searching the workspace…",
        "Pesquisando a área de trabalho…",
    ),
    ("Searching the web…", "Pesquisando na web…"),
    ("Reading the web…", "Lendo a página da web…"),
    ("Writing the answer…", "Escrevendo a resposta…"),
    ("Researching…", "Pesquisando…"),
    (
        "OpenCode isn't running. Open it, then say your phrase or press your shortcut again to retry.",
        "O OpenCode não está em execução. Abra-o e diga sua frase ou pressione seu atalho novamente para tentar de novo.",
    ),
    (
        "OpenCode is out of date. Update it, then say your phrase or press your shortcut again to retry.",
        "O OpenCode está desatualizado. Atualize-o e diga sua frase ou pressione seu atalho novamente para tentar de novo.",
    ),
    (
        "Couldn't start the research session. Say your phrase or press your shortcut again to retry.",
        "Não foi possível iniciar a sessão de pesquisa. Diga sua frase ou pressione seu atalho novamente para tentar de novo.",
    ),
    (
        "The research request failed. Say your phrase or press your shortcut again to retry.",
        "A solicitação de pesquisa falhou. Diga sua frase ou pressione seu atalho novamente para tentar de novo.",
    ),
    (
        "Hex couldn't open the research workspace. Check the folder in Meetings settings, then say your phrase or press your shortcut again to retry.",
        "O Hex não conseguiu abrir a área de trabalho de pesquisa. Verifique a pasta nas configurações de Reuniões e diga sua frase ou pressione seu atalho novamente para tentar de novo.",
    ),
    (
        "The research model couldn't answer. Say your phrase or press your shortcut again to retry.",
        "O modelo de pesquisa não conseguiu responder. Diga sua frase ou pressione seu atalho novamente para tentar de novo.",
    ),
    (
        "The research agent returned no answer. Say your phrase or press your shortcut again to retry.",
        "O agente de pesquisa não retornou resposta. Diga sua frase ou pressione seu atalho novamente para tentar de novo.",
    ),
    (
        "Research took too long and stopped. Say your phrase or press your shortcut again to retry.",
        "A pesquisa demorou demais e foi interrompida. Diga sua frase ou pressione seu atalho novamente para tentar de novo.",
    ),
    (
        "The research session disappeared. Say your phrase or press your shortcut again to retry.",
        "A sessão de pesquisa desapareceu. Diga sua frase ou pressione seu atalho novamente para tentar de novo.",
    ),
    (
        "Hex couldn't confirm the research session is read-only, so it stopped. Say your phrase or press your shortcut again to retry.",
        "O Hex não conseguiu confirmar que a sessão de pesquisa é somente leitura e a interrompeu. Diga sua frase ou pressione seu atalho novamente para tentar de novo.",
    ),
    (
        "Research was cancelled. Say your phrase or press your shortcut again to start over.",
        "A pesquisa foi cancelada. Diga sua frase ou pressione seu atalho novamente para começar de novo.",
    ),
    (
        "Couldn't save the research to this meeting. Try again.",
        "Não foi possível salvar a pesquisa nesta reunião. Tente novamente.",
    ),
    (
        "Uses this folder instead of the active OpenCode workspace",
        "Usa esta pasta em vez da área de trabalho ativa do OpenCode",
    ),
    (
        "Clear research workspace",
        "Limpar área de trabalho de pesquisa",
    ),
    ("No question recorded", "Nenhuma pergunta registrada"),
    (
        "Open {title} from {service} in browser",
        "Abrir {title} de {service} no navegador",
    ),
    ("Answer ready", "Resposta pronta"),
    ("Question: {}", "Pergunta: {}"),
];

pub(super) const RUSSIAN: &[(&str, &str)] = &[
    ("Meeting research", "Исследование встреч"),
    (
        "During a meeting, a spoken phrase or the research shortcut asks your running OpenCode agent a read-only research question, shows the answer on a card beside the recording capsule, and lets you Save it to the meeting",
        "Во время встречи произнесённая фраза или сочетание клавиш исследования задаёт запущенному агенту OpenCode вопрос исследования только для чтения, показывает ответ на карточке рядом с капсулой записи и позволяет сохранить его во встрече",
    ),
    ("Research", "Исследование"),
    ("Sources", "Источники"),
    ("Open {} in browser", "Открыть {} в браузере"),
    ("Research workspace", "Рабочая область исследования"),
    (
        "Choose research workspace: {}",
        "Выбрать рабочую область исследования: {}",
    ),
    ("Research model", "Модель исследования"),
    (
        "Follows your most recently active OpenCode workspace when unset",
        "Если не выбрана, следует за последней активной рабочей областью OpenCode",
    ),
    ("Choose folder…", "Выбрать папку…"),
    (
        "Research models show once Hex connects to OpenCode.",
        "Модели исследования появятся после подключения Hex к OpenCode.",
    ),
    (
        "Start OpenCode to choose a research model. Hex keeps the saved one.",
        "Запустите OpenCode, чтобы выбрать модель исследования. Hex сохранит выбранную.",
    ),
    ("Research phrase", "Фраза исследования"),
    (
        "Say this on your microphone during a meeting to start research",
        "Скажите это в микрофон во время встречи, чтобы начать исследование",
    ),
    (
        "Start research during a recording",
        "Начать исследование во время записи",
    ),
    (
        "Checking the meeting and workspace…",
        "Проверяю встречу и рабочую область…",
    ),
    ("Reading the workspace…", "Читаю рабочую область…"),
    ("Searching the workspace…", "Ищу в рабочей области…"),
    ("Searching the web…", "Ищу в интернете…"),
    ("Reading the web…", "Читаю веб-страницу…"),
    ("Writing the answer…", "Пишу ответ…"),
    ("Researching…", "Исследую…"),
    (
        "OpenCode isn't running. Open it, then say your phrase or press your shortcut again to retry.",
        "OpenCode не запущен. Откройте его, затем скажите фразу или снова нажмите сочетание клавиш, чтобы повторить попытку.",
    ),
    (
        "OpenCode is out of date. Update it, then say your phrase or press your shortcut again to retry.",
        "OpenCode устарел. Обновите его, затем скажите фразу или снова нажмите сочетание клавиш, чтобы повторить попытку.",
    ),
    (
        "Couldn't start the research session. Say your phrase or press your shortcut again to retry.",
        "Не удалось запустить сеанс исследования. Скажите фразу или снова нажмите сочетание клавиш, чтобы повторить попытку.",
    ),
    (
        "The research request failed. Say your phrase or press your shortcut again to retry.",
        "Не удалось выполнить запрос исследования. Скажите фразу или снова нажмите сочетание клавиш, чтобы повторить попытку.",
    ),
    (
        "Hex couldn't open the research workspace. Check the folder in Meetings settings, then say your phrase or press your shortcut again to retry.",
        "Hex не удалось открыть рабочую область исследования. Проверьте папку в настройках встреч, затем скажите фразу или снова нажмите сочетание клавиш, чтобы повторить попытку.",
    ),
    (
        "The research model couldn't answer. Say your phrase or press your shortcut again to retry.",
        "Модель исследования не смогла ответить. Скажите фразу или снова нажмите сочетание клавиш, чтобы повторить попытку.",
    ),
    (
        "The research agent returned no answer. Say your phrase or press your shortcut again to retry.",
        "Агент исследования не вернул ответ. Скажите фразу или снова нажмите сочетание клавиш, чтобы повторить попытку.",
    ),
    (
        "Research took too long and stopped. Say your phrase or press your shortcut again to retry.",
        "Исследование заняло слишком много времени и было остановлено. Скажите фразу или снова нажмите сочетание клавиш, чтобы повторить попытку.",
    ),
    (
        "The research session disappeared. Say your phrase or press your shortcut again to retry.",
        "Сеанс исследования исчез. Скажите фразу или снова нажмите сочетание клавиш, чтобы повторить попытку.",
    ),
    (
        "Hex couldn't confirm the research session is read-only, so it stopped. Say your phrase or press your shortcut again to retry.",
        "Hex не удалось подтвердить, что сеанс исследования доступен только для чтения, поэтому он остановлен. Скажите фразу или снова нажмите сочетание клавиш, чтобы повторить попытку.",
    ),
    (
        "Research was cancelled. Say your phrase or press your shortcut again to start over.",
        "Исследование отменено. Скажите фразу или снова нажмите сочетание клавиш, чтобы начать заново.",
    ),
    (
        "Couldn't save the research to this meeting. Try again.",
        "Не удалось сохранить исследование в этой встрече. Попробуйте снова.",
    ),
    (
        "Uses this folder instead of the active OpenCode workspace",
        "Использует эту папку вместо активной рабочей области OpenCode",
    ),
    (
        "Clear research workspace",
        "Очистить рабочую область исследования",
    ),
    ("No question recorded", "Вопрос не записан"),
    (
        "Open {title} from {service} in browser",
        "Открыть {title} из {service} в браузере",
    ),
    ("Answer ready", "Ответ готов"),
    ("Question: {}", "Вопрос: {}"),
];

pub(super) const HUNGARIAN: &[(&str, &str)] = &[
    ("Meeting research", "Megbeszélés-kutatás"),
    (
        "During a meeting, a spoken phrase or the research shortcut asks your running OpenCode agent a read-only research question, shows the answer on a card beside the recording capsule, and lets you Save it to the meeting",
        "Egy megbeszélés alatt egy kimondott kifejezés vagy a kutatási gyorsbillentyű csak olvasható kutatási kérdést tesz fel a futó OpenCode-ügynöknek, a választ a felvétel-kapszula melletti kártyán mutatja, és engedi elmenteni a megbeszéléshez",
    ),
    ("Research", "Kutatás"),
    ("Sources", "Források"),
    ("Open {} in browser", "{} megnyitása a böngészőben"),
    ("Research workspace", "Kutatási munkaterület"),
    (
        "Choose research workspace: {}",
        "Kutatási munkaterület kiválasztása: {}",
    ),
    ("Research model", "Kutatási modell"),
    (
        "Follows your most recently active OpenCode workspace when unset",
        "Beállítás nélkül a legutóbb használt OpenCode-munkaterületet követi",
    ),
    ("Choose folder…", "Mappa választása…"),
    (
        "Research models show once Hex connects to OpenCode.",
        "A kutatási modellek megjelennek, ha a Hex csatlakozik az OpenCode-hoz.",
    ),
    (
        "Start OpenCode to choose a research model. Hex keeps the saved one.",
        "Indítsd el az OpenCode-ot a kutatási modell kiválasztásához. A Hex megőrzi a mentettet.",
    ),
    ("Research phrase", "Kutatási kifejezés"),
    (
        "Say this on your microphone during a meeting to start research",
        "Mondd ezt a mikrofonba egy megbeszélés alatt egy kutatás indításához",
    ),
    (
        "Start research during a recording",
        "Kutatás indítása felvétel közben",
    ),
    (
        "Checking the meeting and workspace…",
        "A megbeszélés és a munkaterület ellenőrzése…",
    ),
    ("Reading the workspace…", "A munkaterület olvasása…"),
    ("Searching the workspace…", "Keresés a munkaterületen…"),
    ("Searching the web…", "Keresés a weben…"),
    ("Reading the web…", "Weboldal olvasása…"),
    ("Writing the answer…", "A válasz megírása…"),
    ("Researching…", "Kutatás…"),
    (
        "OpenCode isn't running. Open it, then say your phrase or press your shortcut again to retry.",
        "Az OpenCode nem fut. Nyisd meg, majd mondd ki a kifejezést, vagy nyomd meg ismét a gyorsbillentyűt az újrapróbáláshoz.",
    ),
    (
        "OpenCode is out of date. Update it, then say your phrase or press your shortcut again to retry.",
        "Az OpenCode elavult. Frissítsd, majd mondd ki a kifejezést, vagy nyomd meg ismét a gyorsbillentyűt az újrapróbáláshoz.",
    ),
    (
        "Couldn't start the research session. Say your phrase or press your shortcut again to retry.",
        "Nem sikerült elindítani a kutatási munkamenetet. Mondd ki a kifejezést, vagy nyomd meg ismét a gyorsbillentyűt az újrapróbáláshoz.",
    ),
    (
        "The research request failed. Say your phrase or press your shortcut again to retry.",
        "A kutatási kérés nem sikerült. Mondd ki a kifejezést, vagy nyomd meg ismét a gyorsbillentyűt az újrapróbáláshoz.",
    ),
    (
        "Hex couldn't open the research workspace. Check the folder in Meetings settings, then say your phrase or press your shortcut again to retry.",
        "A Hex nem tudta megnyitni a kutatási munkaterületet. Ellenőrizd a mappát a Megbeszélések beállításaiban, majd mondd ki a kifejezést, vagy nyomd meg ismét a gyorsbillentyűt az újrapróbáláshoz.",
    ),
    (
        "The research model couldn't answer. Say your phrase or press your shortcut again to retry.",
        "A kutatási modell nem tudott válaszolni. Mondd ki a kifejezést, vagy nyomd meg ismét a gyorsbillentyűt az újrapróbáláshoz.",
    ),
    (
        "The research agent returned no answer. Say your phrase or press your shortcut again to retry.",
        "A kutatási ügynök nem adott választ. Mondd ki a kifejezést, vagy nyomd meg ismét a gyorsbillentyűt az újrapróbáláshoz.",
    ),
    (
        "Research took too long and stopped. Say your phrase or press your shortcut again to retry.",
        "A kutatás túl sokáig tartott, ezért leállt. Mondd ki a kifejezést, vagy nyomd meg ismét a gyorsbillentyűt az újrapróbáláshoz.",
    ),
    (
        "The research session disappeared. Say your phrase or press your shortcut again to retry.",
        "A kutatási munkamenet eltűnt. Mondd ki a kifejezést, vagy nyomd meg ismét a gyorsbillentyűt az újrapróbáláshoz.",
    ),
    (
        "Hex couldn't confirm the research session is read-only, so it stopped. Say your phrase or press your shortcut again to retry.",
        "A Hex nem tudta megerősíteni, hogy a kutatási munkamenet csak olvasható, ezért leállította. Mondd ki a kifejezést, vagy nyomd meg ismét a gyorsbillentyűt az újrapróbáláshoz.",
    ),
    (
        "Research was cancelled. Say your phrase or press your shortcut again to start over.",
        "A kutatás megszakadt. Mondd ki a kifejezést, vagy nyomd meg ismét a gyorsbillentyűt az elölről kezdéshez.",
    ),
    (
        "Couldn't save the research to this meeting. Try again.",
        "Nem sikerült a kutatást a megbeszéléshez menteni. Próbáld újra.",
    ),
    (
        "Uses this folder instead of the active OpenCode workspace",
        "Ezt a mappát használja az aktív OpenCode-munkaterület helyett",
    ),
    ("Clear research workspace", "Kutatási munkaterület törlése"),
    ("No question recorded", "Nem rögzítettek kérdést"),
    (
        "Open {title} from {service} in browser",
        "{title} megnyitása a {service} szolgáltatásból a böngészőben",
    ),
    ("Answer ready", "A válasz elkészült"),
    ("Question: {}", "Kérdés: {}"),
];

pub(super) const TURKISH: &[(&str, &str)] = &[
    ("Meeting research", "Toplantı araştırması"),
    (
        "During a meeting, a spoken phrase or the research shortcut asks your running OpenCode agent a read-only research question, shows the answer on a card beside the recording capsule, and lets you Save it to the meeting",
        "Bir toplantı sırasında söylenen bir ifade veya araştırma kısayolu, çalışan OpenCode ajanınıza salt okunur bir araştırma sorusu sorar, yanıtı kayıt kapsülünün yanındaki kartta gösterir ve toplantıya kaydetmenize izin verir",
    ),
    ("Research", "Araştırma"),
    ("Sources", "Kaynaklar"),
    ("Open {} in browser", "{} tarayıcıda aç"),
    ("Research workspace", "Araştırma çalışma alanı"),
    (
        "Choose research workspace: {}",
        "Araştırma çalışma alanını seç: {}",
    ),
    ("Research model", "Araştırma modeli"),
    (
        "Follows your most recently active OpenCode workspace when unset",
        "Ayarlanmadığında en son etkin OpenCode çalışma alanını izler",
    ),
    ("Choose folder…", "Klasör seç…"),
    (
        "Research models show once Hex connects to OpenCode.",
        "Araştırma modelleri Hex OpenCode'a bağlandığında görünür.",
    ),
    (
        "Start OpenCode to choose a research model. Hex keeps the saved one.",
        "Araştırma modeli seçmek için OpenCode'u başlatın. Hex kaydedileni korur.",
    ),
    ("Research phrase", "Araştırma ifadesi"),
    (
        "Say this on your microphone during a meeting to start research",
        "Bir toplantı sırasında araştırma başlatmak için bunu mikrofona söyleyin",
    ),
    (
        "Start research during a recording",
        "Kayıt sırasında araştırma başlat",
    ),
    (
        "Checking the meeting and workspace…",
        "Toplantı ve çalışma alanı denetleniyor…",
    ),
    ("Reading the workspace…", "Çalışma alanı okunuyor…"),
    ("Searching the workspace…", "Çalışma alanı taranıyor…"),
    ("Searching the web…", "Web'de aranıyor…"),
    ("Reading the web…", "Web sayfası okunuyor…"),
    ("Writing the answer…", "Yanıt yazılıyor…"),
    ("Researching…", "Araştırılıyor…"),
    (
        "OpenCode isn't running. Open it, then say your phrase or press your shortcut again to retry.",
        "OpenCode çalışmıyor. Onu açın, ardından ifadenizi söyleyin veya yeniden denemek için kısayolunuza tekrar basın.",
    ),
    (
        "OpenCode is out of date. Update it, then say your phrase or press your shortcut again to retry.",
        "OpenCode güncel değil. Güncelleyin, ardından ifadenizi söyleyin veya yeniden denemek için kısayolunuza tekrar basın.",
    ),
    (
        "Couldn't start the research session. Say your phrase or press your shortcut again to retry.",
        "Araştırma oturumu başlatılamadı. İfadenizi söyleyin veya yeniden denemek için kısayolunuza tekrar basın.",
    ),
    (
        "The research request failed. Say your phrase or press your shortcut again to retry.",
        "Araştırma isteği başarısız oldu. İfadenizi söyleyin veya yeniden denemek için kısayolunuza tekrar basın.",
    ),
    (
        "Hex couldn't open the research workspace. Check the folder in Meetings settings, then say your phrase or press your shortcut again to retry.",
        "Hex araştırma çalışma alanını açamadı. Toplantı ayarlarındaki klasörü kontrol edin, ardından ifadenizi söyleyin veya yeniden denemek için kısayolunuza tekrar basın.",
    ),
    (
        "The research model couldn't answer. Say your phrase or press your shortcut again to retry.",
        "Araştırma modeli yanıt veremedi. İfadenizi söyleyin veya yeniden denemek için kısayolunuza tekrar basın.",
    ),
    (
        "The research agent returned no answer. Say your phrase or press your shortcut again to retry.",
        "Araştırma ajanı yanıt döndürmedi. İfadenizi söyleyin veya yeniden denemek için kısayolunuza tekrar basın.",
    ),
    (
        "Research took too long and stopped. Say your phrase or press your shortcut again to retry.",
        "Araştırma çok uzun sürdü ve durduruldu. İfadenizi söyleyin veya yeniden denemek için kısayolunuza tekrar basın.",
    ),
    (
        "The research session disappeared. Say your phrase or press your shortcut again to retry.",
        "Araştırma oturumu kayboldu. İfadenizi söyleyin veya yeniden denemek için kısayolunuza tekrar basın.",
    ),
    (
        "Hex couldn't confirm the research session is read-only, so it stopped. Say your phrase or press your shortcut again to retry.",
        "Hex araştırma oturumunun salt okunur olduğunu doğrulayamadığı için durdurdu. İfadenizi söyleyin veya yeniden denemek için kısayolunuza tekrar basın.",
    ),
    (
        "Research was cancelled. Say your phrase or press your shortcut again to start over.",
        "Araştırma iptal edildi. Baştan başlamak için ifadenizi söyleyin veya kısayolunuza tekrar basın.",
    ),
    (
        "Couldn't save the research to this meeting. Try again.",
        "Araştırma bu toplantıya kaydedilemedi. Yeniden deneyin.",
    ),
    (
        "Uses this folder instead of the active OpenCode workspace",
        "Etkin OpenCode çalışma alanı yerine bu klasörü kullanır",
    ),
    (
        "Clear research workspace",
        "Araştırma çalışma alanını temizle",
    ),
    ("No question recorded", "Kayıtlı soru yok"),
    (
        "Open {title} from {service} in browser",
        "{title} öğesini {service} kaynağından tarayıcıda aç",
    ),
    ("Answer ready", "Yanıt hazır"),
    ("Question: {}", "Soru: {}"),
];
