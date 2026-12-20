//! Labs › Meeting research strings: the Labs card and the research card on
//! the recording capsule.

/// Columns: Polish, Chinese (Simplified), Japanese, German, Spanish, Ukrainian.
#[rustfmt::skip]
pub(super) const TRANSLATIONS: &[(&str, [&str; 6])] = &[
    ("Meeting research", ["Badanie spotkań", "会议研究", "会議リサーチ", "Meeting-Recherche", "Investigación de reuniones", "Дослідження зустрічей"]),
    ("Ask your running OpenCode agent a question during a meeting with a spoken phrase, and read a read-only answer card beside the recording capsule", ["Zadaj uruchomionemu agentowi OpenCode pytanie podczas spotkania wypowiedzianą frazą i czytaj kartę odpowiedzi tylko do odczytu obok kapsuły nagrywania", "在会议中用一句语音短语向正在运行的 OpenCode 智能体提问，并在录制胶囊旁查看只读回答卡片", "会議中に音声フレーズで実行中の OpenCode エージェントに質問し、録音カプセルの横に読み取り専用の回答カードを表示します", "Stelle deinem laufenden OpenCode-Agenten während eines Meetings per gesprochener Phrase eine Frage und lies die schreibgeschützte Antwortkarte neben der Aufnahme-Kapsel", "Haz una pregunta a tu agente OpenCode en ejecución durante una reunión con una frase hablada y lee una tarjeta de respuesta de solo lectura junto a la cápsula de grabación", "Задайте запитання запущеному агенту OpenCode під час зустрічі голосовою фразою й читайте картку відповіді лише для читання поруч із капсулою запису"]),
    ("Researching…", ["Badanie…", "研究中…", "リサーチ中…", "Recherche läuft…", "Investigando…", "Дослідження…"]),
    ("Research", ["Badanie", "研究", "リサーチ", "Recherche", "Investigación", "Дослідження"]),
    ("Checking the meeting and workspace…", ["Sprawdzanie spotkania i obszaru roboczego…", "正在检查会议和工作区…", "会議とワークスペースを確認中…", "Meeting und Arbeitsbereich werden geprüft…", "Revisando la reunión y el espacio de trabajo…", "Перевіряю зустріч і робочий простір…"]),
    ("Update OpenCode 2 to use meeting research", ["Zaktualizuj OpenCode 2, aby korzystać z badania spotkań", "更新 OpenCode 2 以使用会议研究", "会議リサーチを使うには OpenCode 2 を更新してください", "Aktualisiere OpenCode 2, um die Meeting-Recherche zu nutzen", "Actualiza OpenCode 2 para usar la investigación de reuniones", "Оновіть OpenCode 2, щоб користуватися дослідженням зустрічей"]),
    ("Couldn't start the research session", ["Nie udało się rozpocząć sesji badania", "无法启动研究会话", "リサーチセッションを開始できませんでした", "Die Recherche-Sitzung konnte nicht gestartet werden", "No se pudo iniciar la sesión de investigación", "Не вдалося запустити сеанс дослідження"]),
    ("The research request failed", ["Żądanie badania nie powiodło się", "研究请求失败", "リサーチリクエストに失敗しました", "Die Rechercheanfrage ist fehlgeschlagen", "La solicitud de investigación falló", "Не вдалося виконати запит дослідження"]),
    ("The research workspace isn't available", ["Obszar roboczy badania jest niedostępny", "研究工作区不可用", "リサーチ作業領域を利用できません", "Der Recherche-Arbeitsbereich ist nicht verfügbar", "El espacio de trabajo de investigación no está disponible", "Робоча область дослідження недоступна"]),
    ("The research model couldn't answer", ["Model badania nie mógł odpowiedzieć", "研究模型无法回答", "リサーチモデルが回答できませんでした", "Das Recherchemodell konnte nicht antworten", "El modelo de investigación no pudo responder", "Модель дослідження не змогла відповісти"]),
    ("The research agent returned no answer", ["Agent badania nie zwrócił odpowiedzi", "研究智能体没有返回回答", "リサーチエージェントが回答を返しませんでした", "Der Recherche-Agent hat keine Antwort geliefert", "El agente de investigación no devolvió una respuesta", "Агент дослідження не повернув відповіді"]),
    ("Research took too long and stopped", ["Badanie trwało zbyt długo i zostało zatrzymane", "研究耗时过长，已停止", "リサーチに時間がかかりすぎたため停止しました", "Die Recherche hat zu lange gedauert und wurde beendet", "La investigación tardó demasiado y se detuvo", "Дослідження тривало занадто довго й було зупинено"]),
    ("The research session disappeared", ["Sesja badania zniknęła", "研究会话已消失", "リサーチセッションが見つからなくなりました", "Die Recherche-Sitzung ist verschwunden", "La sesión de investigación desapareció", "Сеанс дослідження зник"]),
    ("Couldn't verify the research session is read-only", ["Nie udało się zweryfikować, że sesja badania jest tylko do odczytu", "无法验证研究会话是否为只读", "リサーチセッションが読み取り専用であることを確認できませんでした", "Es konnte nicht bestätigt werden, dass die Recherche-Sitzung schreibgeschützt ist", "No se pudo verificar que la sesión de investigación sea de solo lectura", "Не вдалося перевірити, що сеанс дослідження доступний лише для читання"]),
    ("Research was cancelled", ["Badanie zostało anulowane", "研究已取消", "リサーチはキャンセルされました", "Die Recherche wurde abgebrochen", "La investigación se canceló", "Дослідження скасовано"]),
];

pub(super) const FRENCH: &[(&str, &str)] = &[
    ("Meeting research", "Recherche sur les réunions"),
    (
        "Ask your running OpenCode agent a question during a meeting with a spoken phrase, and read a read-only answer card beside the recording capsule",
        "Pose ta question à ton agent OpenCode en cours d’exécution pendant une réunion avec une phrase parlée et lis une carte de réponse en lecture seule à côté de la capsule d’enregistrement",
    ),
    ("Researching…", "Recherche…"),
    ("Research", "Recherche"),
    (
        "Checking the meeting and workspace…",
        "Vérification de la réunion et de l’espace de travail…",
    ),
    (
        "Update OpenCode 2 to use meeting research",
        "Mets à jour OpenCode 2 pour utiliser la recherche sur les réunions",
    ),
    (
        "Couldn't start the research session",
        "Impossible de démarrer la session de recherche",
    ),
    (
        "The research request failed",
        "La demande de recherche a échoué",
    ),
    (
        "The research workspace isn't available",
        "L’espace de travail de recherche n’est pas disponible",
    ),
    (
        "The research model couldn't answer",
        "Le modèle de recherche n’a pas pu répondre",
    ),
    (
        "The research agent returned no answer",
        "L’agent de recherche n’a renvoyé aucune réponse",
    ),
    (
        "Research took too long and stopped",
        "La recherche a pris trop de temps et s’est arrêtée",
    ),
    (
        "The research session disappeared",
        "La session de recherche a disparu",
    ),
    (
        "Couldn't verify the research session is read-only",
        "Impossible de vérifier que la session de recherche est en lecture seule",
    ),
    ("Research was cancelled", "La recherche a été annulée"),
];

pub(super) const PORTUGUESE: &[(&str, &str)] = &[
    ("Meeting research", "Pesquisa em reuniões"),
    (
        "Ask your running OpenCode agent a question during a meeting with a spoken phrase, and read a read-only answer card beside the recording capsule",
        "Faça uma pergunta ao seu agente OpenCode em execução durante uma reunião com uma frase falada e leia um cartão de resposta somente leitura ao lado da cápsula de gravação",
    ),
    ("Researching…", "Pesquisando…"),
    ("Research", "Pesquisa"),
    (
        "Checking the meeting and workspace…",
        "Verificando a reunião e a área de trabalho…",
    ),
    (
        "Update OpenCode 2 to use meeting research",
        "Atualize o OpenCode 2 para usar a pesquisa em reuniões",
    ),
    (
        "Couldn't start the research session",
        "Não foi possível iniciar a sessão de pesquisa",
    ),
    (
        "The research request failed",
        "A solicitação de pesquisa falhou",
    ),
    (
        "The research workspace isn't available",
        "A área de trabalho de pesquisa não está disponível",
    ),
    (
        "The research model couldn't answer",
        "O modelo de pesquisa não conseguiu responder",
    ),
    (
        "The research agent returned no answer",
        "O agente de pesquisa não retornou resposta",
    ),
    (
        "Research took too long and stopped",
        "A pesquisa demorou demais e foi interrompida",
    ),
    (
        "The research session disappeared",
        "A sessão de pesquisa desapareceu",
    ),
    (
        "Couldn't verify the research session is read-only",
        "Não foi possível verificar se a sessão de pesquisa é somente leitura",
    ),
    ("Research was cancelled", "A pesquisa foi cancelada"),
];

pub(super) const RUSSIAN: &[(&str, &str)] = &[
    ("Meeting research", "Исследование встреч"),
    (
        "Ask your running OpenCode agent a question during a meeting with a spoken phrase, and read a read-only answer card beside the recording capsule",
        "Задайте вопрос запущенному агенту OpenCode во время встречи голосовой фразой и читайте карточку ответа только для чтения рядом с капсулой записи",
    ),
    ("Researching…", "Исследую…"),
    ("Research", "Исследование"),
    (
        "Checking the meeting and workspace…",
        "Проверяю встречу и рабочую область…",
    ),
    (
        "Update OpenCode 2 to use meeting research",
        "Обновите OpenCode 2, чтобы использовать исследование встреч",
    ),
    (
        "Couldn't start the research session",
        "Не удалось запустить сеанс исследования",
    ),
    (
        "The research request failed",
        "Не удалось выполнить запрос исследования",
    ),
    (
        "The research workspace isn't available",
        "Рабочая область исследования недоступна",
    ),
    (
        "The research model couldn't answer",
        "Модель исследования не смогла ответить",
    ),
    (
        "The research agent returned no answer",
        "Агент исследования не вернул ответ",
    ),
    (
        "Research took too long and stopped",
        "Исследование заняло слишком много времени и было остановлено",
    ),
    (
        "The research session disappeared",
        "Сеанс исследования исчез",
    ),
    (
        "Couldn't verify the research session is read-only",
        "Не удалось проверить, что сеанс исследования доступен только для чтения",
    ),
    ("Research was cancelled", "Исследование отменено"),
];

pub(super) const HUNGARIAN: &[(&str, &str)] = &[
    ("Meeting research", "Megbeszélés-kutatás"),
    (
        "Ask your running OpenCode agent a question during a meeting with a spoken phrase, and read a read-only answer card beside the recording capsule",
        "Tegyél fel kérdést a futó OpenCode-ügynöknek egy megbeszélés alatt kimondott kifejezéssel, és olvasd a csak olvasható válaszkártyát a felvétel-kapszula mellett",
    ),
    ("Researching…", "Kutatok…"),
    ("Research", "Kutatás"),
    (
        "Checking the meeting and workspace…",
        "A megbeszélés és a munkaterület ellenőrzése…",
    ),
    (
        "Update OpenCode 2 to use meeting research",
        "Frissítsd az OpenCode 2-t a megbeszélés-kutatás használatához",
    ),
    (
        "Couldn't start the research session",
        "Nem sikerült elindítani a kutatási munkamenetet",
    ),
    (
        "The research request failed",
        "A kutatási kérés nem sikerült",
    ),
    (
        "The research workspace isn't available",
        "A kutatási munkaterület nem érhető el",
    ),
    (
        "The research model couldn't answer",
        "A kutatási modell nem tudott válaszolni",
    ),
    (
        "The research agent returned no answer",
        "A kutatási ügynök nem adott választ",
    ),
    (
        "Research took too long and stopped",
        "A kutatás túl sokáig tartott, ezért leállt",
    ),
    (
        "The research session disappeared",
        "A kutatási munkamenet eltűnt",
    ),
    (
        "Couldn't verify the research session is read-only",
        "Nem sikerült ellenőrizni, hogy a kutatási munkamenet csak olvasható-e",
    ),
    ("Research was cancelled", "A kutatás megszakadt"),
];

pub(super) const TURKISH: &[(&str, &str)] = &[
    ("Meeting research", "Toplantı araştırması"),
    (
        "Ask your running OpenCode agent a question during a meeting with a spoken phrase, and read a read-only answer card beside the recording capsule",
        "Bir toplantı sırasında konuşulan bir ifadeyle çalışan OpenCode ajanınıza soru sorun ve kayıt kapsülünün yanındaki salt okunur yanıt kartını okuyun",
    ),
    ("Researching…", "Araştırılıyor…"),
    ("Research", "Araştırma"),
    (
        "Checking the meeting and workspace…",
        "Toplantı ve çalışma alanı denetleniyor…",
    ),
    (
        "Update OpenCode 2 to use meeting research",
        "Toplantı araştırmasını kullanmak için OpenCode 2'yi güncelleyin",
    ),
    (
        "Couldn't start the research session",
        "Araştırma oturumu başlatılamadı",
    ),
    (
        "The research request failed",
        "Araştırma isteği başarısız oldu",
    ),
    (
        "The research workspace isn't available",
        "Araştırma çalışma alanı kullanılamıyor",
    ),
    (
        "The research model couldn't answer",
        "Araştırma modeli yanıt veremedi",
    ),
    (
        "The research agent returned no answer",
        "Araştırma ajanı yanıt döndürmedi",
    ),
    (
        "Research took too long and stopped",
        "Araştırma çok uzun sürdü ve durduruldu",
    ),
    (
        "The research session disappeared",
        "Araştırma oturumu kayboldu",
    ),
    (
        "Couldn't verify the research session is read-only",
        "Araştırma oturumunun salt okunur olduğu doğrulanamadı",
    ),
    ("Research was cancelled", "Araştırma iptal edildi"),
];
