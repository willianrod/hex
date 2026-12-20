//! Labs › Meeting research strings: the Labs card and the research card on
//! the recording capsule.

/// Columns: Polish, Chinese (Simplified), Japanese, German, Spanish, Ukrainian.
#[rustfmt::skip]
pub(super) const TRANSLATIONS: &[(&str, [&str; 6])] = &[
    ("Meeting research", ["Badanie spotkań", "会议研究", "会議リサーチ", "Meeting-Recherche", "Investigación de reuniones", "Дослідження зустрічей"]),
    ("Ask your running OpenCode agent a question during a meeting with a spoken phrase, and read a read-only answer card beside the recording capsule", ["Zadaj uruchomionemu agentowi OpenCode pytanie podczas spotkania wypowiedzianą frazą i czytaj kartę odpowiedzi tylko do odczytu obok kapsuły nagrywania", "在会议中用一句语音短语向正在运行的 OpenCode 智能体提问，并在录制胶囊旁查看只读回答卡片", "会議中に音声フレーズで実行中の OpenCode エージェントに質問し、録音カプセルの横に読み取り専用の回答カードを表示します", "Stelle deinem laufenden OpenCode-Agenten während eines Meetings per gesprochener Phrase eine Frage und lies die schreibgeschützte Antwortkarte neben der Aufnahme-Kapsel", "Haz una pregunta a tu agente OpenCode en ejecución durante una reunión con una frase hablada y lee una tarjeta de respuesta de solo lectura junto a la cápsula de grabación", "Задайте запитання запущеному агенту OpenCode під час зустрічі голосовою фразою й читайте картку відповіді лише для читання поруч із капсулою запису"]),
    ("Research", ["Badanie", "研究", "リサーチ", "Recherche", "Investigación", "Дослідження"]),
    ("Research phrase", ["Fraza badania", "研究短语", "リサーチフレーズ", "Recherche-Phrase", "Frase de investigación", "Фраза дослідження"]),
    ("Say this on your microphone during a meeting to start research", ["Powiedz to do mikrofonu podczas spotkania, aby rozpocząć badanie", "在会议期间对着麦克风说出此短语即可开始研究", "会議中にマイクに向かってこのフレーズを言うとリサーチが始まります", "Sprich dies während eines Meetings ins Mikrofon, um eine Recherche zu starten", "Di esto por el micrófono durante una reunión para iniciar una investigación", "Вимовте це в мікрофон під час зустрічі, щоб почати дослідження"]),
    ("Start research during a recording", ["Rozpocznij badanie podczas nagrywania", "在录制期间开始研究", "録音中にリサーチを開始", "Während einer Aufnahme eine Recherche starten", "Iniciar una investigación durante una grabación", "Почати дослідження під час запису"]),
    ("Checking the meeting and workspace…", ["Sprawdzanie spotkania i obszaru roboczego…", "正在检查会议和工作区…", "会議とワークスペースを確認中…", "Meeting und Arbeitsbereich werden geprüft…", "Revisando la reunión y el espacio de trabajo…", "Перевіряю зустріч і робочий простір…"]),
    ("OpenCode isn't running. Open it, then trigger research again.", ["OpenCode nie jest uruchomiony. Otwórz go, a następnie ponownie wywołaj badanie.", "OpenCode 未运行。请打开它，然后再次触发研究。", "OpenCode が実行されていません。OpenCode を開いてから、再度リサーチを実行してください。", "OpenCode läuft nicht. Öffne es und löse die Recherche dann erneut aus.", "OpenCode no se está ejecutando. Ábrelo y vuelve a activar la investigación.", "OpenCode не запущено. Відкрийте його, а потім знову запустіть дослідження."]),
    ("OpenCode 2 is out of date. Update it, then trigger research again.", ["OpenCode 2 jest nieaktualny. Zaktualizuj go, a następnie ponownie wywołaj badanie.", "OpenCode 2 已过时。请更新它，然后再次触发研究。", "OpenCode 2 が古くなっています。更新してから、再度リサーチを実行してください。", "OpenCode 2 ist veraltet. Aktualisiere es und löse die Recherche dann erneut aus.", "OpenCode 2 está desactualizado. Actualízalo y vuelve a activar la investigación.", "OpenCode 2 застарів. Оновіть його, а потім знову запустіть дослідження."]),
    ("Couldn't start the research session. Trigger research again to retry.", ["Nie udało się rozpocząć sesji badania. Ponownie wywołaj badanie, aby spróbować jeszcze raz.", "无法启动研究会话。请再次触发研究以重试。", "リサーチセッションを開始できませんでした。再度リサーチを実行して再試行してください。", "Die Recherche-Sitzung konnte nicht gestartet werden. Löse die Recherche erneut aus, um es noch einmal zu versuchen.", "No se pudo iniciar la sesión de investigación. Vuelve a activar la investigación para reintentar.", "Не вдалося запустити сеанс дослідження. Знову запустіть дослідження, щоб повторити спробу."]),
    ("The research request failed. Trigger research again to retry.", ["Żądanie badania nie powiodło się. Ponownie wywołaj badanie, aby spróbować jeszcze raz.", "研究请求失败。请再次触发研究以重试。", "リサーチリクエストに失敗しました。再度リサーチを実行して再試行してください。", "Die Rechercheanfrage ist fehlgeschlagen. Löse die Recherche erneut aus, um es noch einmal zu versuchen.", "La solicitud de investigación falló. Vuelve a activar la investigación para reintentar.", "Не вдалося виконати запит дослідження. Знову запустіть дослідження, щоб повторити спробу."]),
    ("The research workspace isn't available. Check the workspace, then trigger research again.", ["Obszar roboczy badania jest niedostępny. Sprawdź obszar roboczy, a następnie ponownie wywołaj badanie.", "研究工作区不可用。请检查工作区，然后再次触发研究。", "リサーチ作業領域を利用できません。作業領域を確認してから、再度リサーチを実行してください。", "Der Recherche-Arbeitsbereich ist nicht verfügbar. Prüfe den Arbeitsbereich und löse die Recherche dann erneut aus.", "El espacio de trabajo de investigación no está disponible. Compruébalo y vuelve a activar la investigación.", "Робоча область дослідження недоступна. Перевірте робочу область, а потім знову запустіть дослідження."]),
    ("The research model couldn't answer. Trigger research again to retry.", ["Model badania nie mógł odpowiedzieć. Ponownie wywołaj badanie, aby spróbować jeszcze raz.", "研究模型无法回答。请再次触发研究以重试。", "リサーチモデルが回答できませんでした。再度リサーチを実行して再試行してください。", "Das Recherchemodell konnte nicht antworten. Löse die Recherche erneut aus, um es noch einmal zu versuchen.", "El modelo de investigación no pudo responder. Vuelve a activar la investigación para reintentar.", "Модель дослідження не змогла відповісти. Знову запустіть дослідження, щоб повторити спробу."]),
    ("The research agent returned no answer. Trigger research again to retry.", ["Agent badania nie zwrócił odpowiedzi. Ponownie wywołaj badanie, aby spróbować jeszcze raz.", "研究智能体没有返回回答。请再次触发研究以重试。", "リサーチエージェントが回答を返しませんでした。再度リサーチを実行して再試行してください。", "Der Recherche-Agent hat keine Antwort geliefert. Löse die Recherche erneut aus, um es noch einmal zu versuchen.", "El agente de investigación no devolvió una respuesta. Vuelve a activar la investigación para reintentar.", "Агент дослідження не повернув відповіді. Знову запустіть дослідження, щоб повторити спробу."]),
    ("Research took too long and stopped. Trigger research again to retry.", ["Badanie trwało zbyt długo i zostało zatrzymane. Ponownie wywołaj badanie, aby spróbować jeszcze raz.", "研究耗时过长，已停止。请再次触发研究以重试。", "リサーチに時間がかかりすぎたため停止しました。再度リサーチを実行して再試行してください。", "Die Recherche hat zu lange gedauert und wurde beendet. Löse die Recherche erneut aus, um es noch einmal zu versuchen.", "La investigación tardó demasiado y se detuvo. Vuelve a activar la investigación para reintentar.", "Дослідження тривало занадто довго й було зупинено. Знову запустіть дослідження, щоб повторити спробу."]),
    ("The research session disappeared. Trigger research again to retry.", ["Sesja badania zniknęła. Ponownie wywołaj badanie, aby spróbować jeszcze raz.", "研究会话已消失。请再次触发研究以重试。", "リサーチセッションがなくなりました。再度リサーチを実行して再試行してください。", "Die Recherche-Sitzung ist verschwunden. Löse die Recherche erneut aus, um es noch einmal zu versuchen.", "La sesión de investigación desapareció. Vuelve a activar la investigación para reintentar.", "Сеанс дослідження зник. Знову запустіть дослідження, щоб повторити спробу."]),
    ("Couldn't verify the research session is read-only. Trigger research again to retry.", ["Nie udało się zweryfikować, że sesja badania jest tylko do odczytu. Ponownie wywołaj badanie, aby spróbować jeszcze raz.", "无法验证研究会话是否为只读。请再次触发研究以重试。", "リサーチセッションが読み取り専用であることを確認できませんでした。再度リサーチを実行して再試行してください。", "Es konnte nicht bestätigt werden, dass die Recherche-Sitzung schreibgeschützt ist. Löse die Recherche erneut aus, um es noch einmal zu versuchen.", "No se pudo verificar que la sesión de investigación sea de solo lectura. Vuelve a activar la investigación para reintentar.", "Не вдалося перевірити, що сеанс дослідження доступний лише для читання. Знову запустіть дослідження, щоб повторити спробу."]),
    ("Research was cancelled. Trigger research again to start over.", ["Badanie zostało anulowane. Ponownie wywołaj badanie, aby rozpocząć od nowa.", "研究已取消。请再次触发研究以重新开始。", "リサーチはキャンセルされました。再度リサーチを実行して最初からやり直してください。", "Die Recherche wurde abgebrochen. Löse die Recherche erneut aus, um von vorn zu beginnen.", "La investigación se canceló. Vuelve a activar la investigación para empezar de nuevo.", "Дослідження скасовано. Знову запустіть дослідження, щоб почати заново."]),
];

pub(super) const FRENCH: &[(&str, &str)] = &[
    ("Meeting research", "Recherche sur les réunions"),
    (
        "Ask your running OpenCode agent a question during a meeting with a spoken phrase, and read a read-only answer card beside the recording capsule",
        "Pose ta question à ton agent OpenCode en cours d’exécution pendant une réunion avec une phrase parlée et lis une carte de réponse en lecture seule à côté de la capsule d’enregistrement",
    ),
    ("Research", "Recherche"),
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
    (
        "OpenCode isn't running. Open it, then trigger research again.",
        "OpenCode n’est pas en cours d’exécution. Ouvre-le, puis déclenche à nouveau la recherche.",
    ),
    (
        "OpenCode 2 is out of date. Update it, then trigger research again.",
        "OpenCode 2 n’est plus à jour. Mets-le à jour, puis déclenche à nouveau la recherche.",
    ),
    (
        "Couldn't start the research session. Trigger research again to retry.",
        "Impossible de démarrer la session de recherche. Déclenche à nouveau la recherche pour réessayer.",
    ),
    (
        "The research request failed. Trigger research again to retry.",
        "La demande de recherche a échoué. Déclenche à nouveau la recherche pour réessayer.",
    ),
    (
        "The research workspace isn't available. Check the workspace, then trigger research again.",
        "L’espace de travail de recherche n’est pas disponible. Vérifie l’espace de travail, puis déclenche à nouveau la recherche.",
    ),
    (
        "The research model couldn't answer. Trigger research again to retry.",
        "Le modèle de recherche n’a pas pu répondre. Déclenche à nouveau la recherche pour réessayer.",
    ),
    (
        "The research agent returned no answer. Trigger research again to retry.",
        "L’agent de recherche n’a renvoyé aucune réponse. Déclenche à nouveau la recherche pour réessayer.",
    ),
    (
        "Research took too long and stopped. Trigger research again to retry.",
        "La recherche a pris trop de temps et s’est arrêtée. Déclenche à nouveau la recherche pour réessayer.",
    ),
    (
        "The research session disappeared. Trigger research again to retry.",
        "La session de recherche a disparu. Déclenche à nouveau la recherche pour réessayer.",
    ),
    (
        "Couldn't verify the research session is read-only. Trigger research again to retry.",
        "Impossible de vérifier que la session de recherche est en lecture seule. Déclenche à nouveau la recherche pour réessayer.",
    ),
    (
        "Research was cancelled. Trigger research again to start over.",
        "La recherche a été annulée. Déclenche à nouveau la recherche pour recommencer.",
    ),
];

pub(super) const PORTUGUESE: &[(&str, &str)] = &[
    ("Meeting research", "Pesquisa em reuniões"),
    (
        "Ask your running OpenCode agent a question during a meeting with a spoken phrase, and read a read-only answer card beside the recording capsule",
        "Faça uma pergunta ao seu agente OpenCode em execução durante uma reunião com uma frase falada e leia um cartão de resposta somente leitura ao lado da cápsula de gravação",
    ),
    ("Research", "Pesquisa"),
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
    (
        "OpenCode isn't running. Open it, then trigger research again.",
        "O OpenCode não está em execução. Abra-o e acione a pesquisa novamente.",
    ),
    (
        "OpenCode 2 is out of date. Update it, then trigger research again.",
        "O OpenCode 2 está desatualizado. Atualize-o e acione a pesquisa novamente.",
    ),
    (
        "Couldn't start the research session. Trigger research again to retry.",
        "Não foi possível iniciar a sessão de pesquisa. Acione a pesquisa novamente para tentar de novo.",
    ),
    (
        "The research request failed. Trigger research again to retry.",
        "A solicitação de pesquisa falhou. Acione a pesquisa novamente para tentar de novo.",
    ),
    (
        "The research workspace isn't available. Check the workspace, then trigger research again.",
        "A área de trabalho de pesquisa não está disponível. Verifique a área de trabalho e acione a pesquisa novamente.",
    ),
    (
        "The research model couldn't answer. Trigger research again to retry.",
        "O modelo de pesquisa não conseguiu responder. Acione a pesquisa novamente para tentar de novo.",
    ),
    (
        "The research agent returned no answer. Trigger research again to retry.",
        "O agente de pesquisa não retornou resposta. Acione a pesquisa novamente para tentar de novo.",
    ),
    (
        "Research took too long and stopped. Trigger research again to retry.",
        "A pesquisa demorou demais e foi interrompida. Acione a pesquisa novamente para tentar de novo.",
    ),
    (
        "The research session disappeared. Trigger research again to retry.",
        "A sessão de pesquisa desapareceu. Acione a pesquisa novamente para tentar de novo.",
    ),
    (
        "Couldn't verify the research session is read-only. Trigger research again to retry.",
        "Não foi possível verificar se a sessão de pesquisa é somente leitura. Acione a pesquisa novamente para tentar de novo.",
    ),
    (
        "Research was cancelled. Trigger research again to start over.",
        "A pesquisa foi cancelada. Acione a pesquisa novamente para começar de novo.",
    ),
];

pub(super) const RUSSIAN: &[(&str, &str)] = &[
    ("Meeting research", "Исследование встреч"),
    (
        "Ask your running OpenCode agent a question during a meeting with a spoken phrase, and read a read-only answer card beside the recording capsule",
        "Задайте вопрос запущенному агенту OpenCode во время встречи голосовой фразой и читайте карточку ответа только для чтения рядом с капсулой записи",
    ),
    ("Research", "Исследование"),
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
    (
        "OpenCode isn't running. Open it, then trigger research again.",
        "OpenCode не запущен. Откройте его, затем снова запустите исследование.",
    ),
    (
        "OpenCode 2 is out of date. Update it, then trigger research again.",
        "OpenCode 2 устарел. Обновите его, затем снова запустите исследование.",
    ),
    (
        "Couldn't start the research session. Trigger research again to retry.",
        "Не удалось запустить сеанс исследования. Снова запустите исследование, чтобы повторить попытку.",
    ),
    (
        "The research request failed. Trigger research again to retry.",
        "Не удалось выполнить запрос исследования. Снова запустите исследование, чтобы повторить попытку.",
    ),
    (
        "The research workspace isn't available. Check the workspace, then trigger research again.",
        "Рабочая область исследования недоступна. Проверьте рабочую область, затем снова запустите исследование.",
    ),
    (
        "The research model couldn't answer. Trigger research again to retry.",
        "Модель исследования не смогла ответить. Снова запустите исследование, чтобы повторить попытку.",
    ),
    (
        "The research agent returned no answer. Trigger research again to retry.",
        "Агент исследования не вернул ответ. Снова запустите исследование, чтобы повторить попытку.",
    ),
    (
        "Research took too long and stopped. Trigger research again to retry.",
        "Исследование заняло слишком много времени и было остановлено. Снова запустите исследование, чтобы повторить попытку.",
    ),
    (
        "The research session disappeared. Trigger research again to retry.",
        "Сеанс исследования исчез. Снова запустите исследование, чтобы повторить попытку.",
    ),
    (
        "Couldn't verify the research session is read-only. Trigger research again to retry.",
        "Не удалось проверить, что сеанс исследования доступен только для чтения. Снова запустите исследование, чтобы повторить попытку.",
    ),
    (
        "Research was cancelled. Trigger research again to start over.",
        "Исследование отменено. Снова запустите исследование, чтобы начать заново.",
    ),
];

pub(super) const HUNGARIAN: &[(&str, &str)] = &[
    ("Meeting research", "Megbeszélés-kutatás"),
    (
        "Ask your running OpenCode agent a question during a meeting with a spoken phrase, and read a read-only answer card beside the recording capsule",
        "Tegyél fel kérdést a futó OpenCode-ügynöknek egy megbeszélés alatt kimondott kifejezéssel, és olvasd a csak olvasható válaszkártyát a felvétel-kapszula mellett",
    ),
    ("Research", "Kutatás"),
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
    (
        "OpenCode isn't running. Open it, then trigger research again.",
        "Az OpenCode nem fut. Nyisd meg, majd indítsd újra a kutatást.",
    ),
    (
        "OpenCode 2 is out of date. Update it, then trigger research again.",
        "Az OpenCode 2 elavult. Frissítsd, majd indítsd újra a kutatást.",
    ),
    (
        "Couldn't start the research session. Trigger research again to retry.",
        "Nem sikerült elindítani a kutatási munkamenetet. Indítsd újra a kutatást az újrapróbáláshoz.",
    ),
    (
        "The research request failed. Trigger research again to retry.",
        "A kutatási kérés nem sikerült. Indítsd újra a kutatást az újrapróbáláshoz.",
    ),
    (
        "The research workspace isn't available. Check the workspace, then trigger research again.",
        "A kutatási munkaterület nem érhető el. Ellenőrizd a munkaterületet, majd indítsd újra a kutatást.",
    ),
    (
        "The research model couldn't answer. Trigger research again to retry.",
        "A kutatási modell nem tudott válaszolni. Indítsd újra a kutatást az újrapróbáláshoz.",
    ),
    (
        "The research agent returned no answer. Trigger research again to retry.",
        "A kutatási ügynök nem adott választ. Indítsd újra a kutatást az újrapróbáláshoz.",
    ),
    (
        "Research took too long and stopped. Trigger research again to retry.",
        "A kutatás túl sokáig tartott, ezért leállt. Indítsd újra a kutatást az újrapróbáláshoz.",
    ),
    (
        "The research session disappeared. Trigger research again to retry.",
        "A kutatási munkamenet eltűnt. Indítsd újra a kutatást az újrapróbáláshoz.",
    ),
    (
        "Couldn't verify the research session is read-only. Trigger research again to retry.",
        "Nem sikerült ellenőrizni, hogy a kutatási munkamenet csak olvasható-e. Indítsd újra a kutatást az újrapróbáláshoz.",
    ),
    (
        "Research was cancelled. Trigger research again to start over.",
        "A kutatás megszakadt. Indítsd újra a kutatást az elölről kezdéshez.",
    ),
];

pub(super) const TURKISH: &[(&str, &str)] = &[
    ("Meeting research", "Toplantı araştırması"),
    (
        "Ask your running OpenCode agent a question during a meeting with a spoken phrase, and read a read-only answer card beside the recording capsule",
        "Bir toplantı sırasında konuşulan bir ifadeyle çalışan OpenCode ajanınıza soru sorun ve kayıt kapsülünün yanındaki salt okunur yanıt kartını okuyun",
    ),
    ("Research", "Araştırma"),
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
    (
        "OpenCode isn't running. Open it, then trigger research again.",
        "OpenCode çalışmıyor. Onu açın, ardından araştırmayı yeniden tetikleyin.",
    ),
    (
        "OpenCode 2 is out of date. Update it, then trigger research again.",
        "OpenCode 2 güncel değil. Güncelleyin, ardından araştırmayı yeniden tetikleyin.",
    ),
    (
        "Couldn't start the research session. Trigger research again to retry.",
        "Araştırma oturumu başlatılamadı. Yeniden denemek için araştırmayı tekrar tetikleyin.",
    ),
    (
        "The research request failed. Trigger research again to retry.",
        "Araştırma isteği başarısız oldu. Yeniden denemek için araştırmayı tekrar tetikleyin.",
    ),
    (
        "The research workspace isn't available. Check the workspace, then trigger research again.",
        "Araştırma çalışma alanı kullanılamıyor. Çalışma alanını kontrol edin, ardından araştırmayı yeniden tetikleyin.",
    ),
    (
        "The research model couldn't answer. Trigger research again to retry.",
        "Araştırma modeli yanıt veremedi. Yeniden denemek için araştırmayı tekrar tetikleyin.",
    ),
    (
        "The research agent returned no answer. Trigger research again to retry.",
        "Araştırma ajanı yanıt döndürmedi. Yeniden denemek için araştırmayı tekrar tetikleyin.",
    ),
    (
        "Research took too long and stopped. Trigger research again to retry.",
        "Araştırma çok uzun sürdü ve durduruldu. Yeniden denemek için araştırmayı tekrar tetikleyin.",
    ),
    (
        "The research session disappeared. Trigger research again to retry.",
        "Araştırma oturumu kayboldu. Yeniden denemek için araştırmayı tekrar tetikleyin.",
    ),
    (
        "Couldn't verify the research session is read-only. Trigger research again to retry.",
        "Araştırma oturumunun salt okunur olduğu doğrulanamadı. Yeniden denemek için araştırmayı tekrar tetikleyin.",
    ),
    (
        "Research was cancelled. Trigger research again to start over.",
        "Araştırma iptal edildi. Baştan başlamak için araştırmayı yeniden tetikleyin.",
    ),
];
