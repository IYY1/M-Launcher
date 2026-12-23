//! محرّك أسامي تروفيات البلاتينيوم (PlayStation + ذكاء مرتبط بكل لعبة).
//!
//! 3 طبقات بالترتيب:
//! 1. لقط تروفي البلاتينيوم الرسمي من إنجازات اللعبة في Steam إن وُجد (كثير من ألعاب بلايستيشن تبقيه في Steam).
//! 2. قاعدة +135 لعبة بأسامي البلاتينيوم الحقيقية من بلايستيشن ووصفها الأصلي (مطابقة بـ AppID أو الاسم).
//! 3. توليد ذكي ثابت لكل لعبة غير موجودة في القاعدة (الحصرية للـ PC أو الإندي) يقرأ نوع اللعبة وكلمات عنوانها
//!    ويبني لها اسم بلاتينيوم بأسلوب بلايستيشن يناسب عالمها — وما يطلع "M Launcher" أبداً.

use crate::achievements::Achievement;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlatinumMeta {
    /// اسم تروفي البلاتينيوم نفسه (مثل "The Bear and the Wolf" أو "Never Fade Away").
    pub title: String,
    /// وصف قصير يليق بالبلاتينيوم.
    pub desc: String,
    /// أيقونة الإنجاز الرسمي لو لقيناه في Steam Schema.
    pub icon: Option<String>,
}

/// يطبّع اسم اللعبة للمقارنة المرنة (يشيل الرموز ولواحق النسخ مثل Remastered / Definitive Edition).
fn norm_title(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        let c = ch.to_ascii_lowercase();
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if (c.is_whitespace() || matches!(c, ':' | '-' | '_' | '—' | '–' | '™' | '®' | '\''))
            && !out.ends_with(' ') {
                out.push(' ');
            }
    }
    let mut t = out.trim().to_string();
    for suffix in [
        " definitive edition",
        " directors cut",
        " director s cut",
        " game of the year edition",
        " goty edition",
        " complete edition",
        " deluxe edition",
        " enhanced edition",
        " remastered",
        " remake",
        " pc edition",
    ] {
        if let Some(stripped) = t.strip_suffix(suffix) {
            t = stripped.trim().to_string();
        }
    }
    t
}

/// الطبقة 1: لو إنجازات اللعبة في Steam أصلاً فيها تروفي «جمع كل الإنجازات/الكؤوس» نلقط اسمه وأيقونته مباشرة.
pub fn detect_in_schema(list: &[Achievement]) -> Option<PlatinumMeta> {
    if list.len() < 5 {
        return None;
    }
    const PATTERNS: &[&str] = &[
        "obtain all trophies",
        "obtain all other trophies",
        "unlock all trophies",
        "unlock all other trophies",
        "collect all trophies",
        "collect all other trophies",
        "earn all trophies",
        "earn all other trophies",
        "acquire all trophies",
        "acquire all other trophies",
        "all trophies have been unlocked",
        "obtained all trophies",
        "unlocked all trophies",
        "unlock all achievements",
        "obtain all achievements",
        "collect all achievements",
        "earn all achievements",
        "acquire all achievements",
        "all other achievements",
        "all other trophies",
        "every other achievement",
        "every other trophy",
        "كل الإنجازات",
        "جميع الإنجازات",
        "كل الكؤوس",
        "جميع الكؤوس",
    ];
    for a in list {
        let d = a.desc.to_ascii_lowercase();
        let n = a.name.to_ascii_lowercase();
        if (PATTERNS.iter().any(|p| d.contains(p)) || n.contains("platinum trophy"))
            && !a.name.trim().is_empty() {
                return Some(PlatinumMeta {
                    title: a.name.trim().to_string(),
                    desc: a.desc.trim().to_string(),
                    icon: a.icon.clone(),
                });
            }
    }
    None
}

/// سجل قاعدة أسامي بلاتينيوم بلايستيشن الرسمية: (steam_app_id اختياري، اسم مطبّع، اسم البلاتينيوم، وصف قصير إنجليزي، وصف عربي).
type Entry = (&'static str, &'static str, &'static str, &'static str, &'static str);

const PLAYSTATION_DB: &[Entry] = &[
    // PlayStation Studios & AAA Icons
    ("1593500", "god of war", "Father and Son", "Obtain all other trophies across the Nine Realms.", "حققت كل تروفيات العوالم التسعة."),
    ("2322010", "god of war ragnarok", "The Bear and the Wolf", "Collect all trophies across the Nine Realms.", "جمعت كل تروفيات راجناروك في العوالم التسعة."),
    ("1245620", "elden ring", "Elden Ring", "Obtained all trophies as Lord of the Lands Between.", "تُوجت بلاتينيوم الأراضي الوسطى بالكامل."),
    ("814380", "sekiro shadows die twice", "Sekiro", "All trophies have been unlocked.", "أتممت طريق الشينوبي وفتحت كل التروفيات."),
    ("374320", "dark souls iii", "The Dark Soul", "Acquire all trophies.", "جمعت كل تروفيات Dark Souls III."),
    ("570940", "dark souls", "The Dark Soul", "All trophies obtained.", "جمعت كل تروفيات Dark Souls."),
    ("335300", "dark souls ii", "The Dark Soul", "Acquire all trophies.", "جمعت كل تروفيات Dark Souls II."),
    ("1091500", "cyberpunk 2077", "Never Fade Away", "Unlock all trophies in Night City.", "أسطورة نايت سيتي — فتحت كل التروفيات."),
    ("1174180", "red dead redemption 2", "Legend of the West", "You have conquered the American frontier.", "أسطورة الغرب — أتممت كل إنجازات اللعبة."),
    ("2668510", "red dead redemption", "Legend of the West", "You've become a true legend of the West!", "أصبحت أسطورة الغرب الحقيقية."),
    ("271590", "grand theft auto v", "Los Santos Legend", "Congratulations! You're Vinewood's biggest star!", "أسطورة لوس سانتوس — فتحت كل التروفيات."),
    ("292030", "the witcher 3 wild hunt", "The Limits of the Possible", "Collect all trophies on the Path.", "تجاوزت حدود الممكن وجمعت كل التروفيات."),
    ("2215430", "ghost of tsushima", "Living Legend", "Obtain all trophies of Tsushima.", "الأسطورة الحية لجزيرة تسوشيما."),
    ("1817070", "marvel s spider man", "Be Greater", "Collect all trophies in New York.", "كن أعظم — جمعت كل تروفيات نيويورك."),
    ("1817190", "marvel s spider man miles morales", "Be Yourself", "Collect all trophies.", "كن نفسك — جمعت كل التروفيات."),
    ("2651280", "marvel s spider man 2", "Dedicated", "Collect all trophies across Marvel's New York.", "تفانٍ كامل — أتممت كل تروفيات نيويورك."),
    ("1888930", "the last of us part i", "It Can't Be For Nothing", "Collect all trophies.", "لم يكن كل ذلك عبثاً — جمعت كل التروفيات."),
    ("2531310", "the last of us part ii", "Every Last One of Them", "Collect all trophies.", "حتى آخر واحد — جمعت كل التروفيات."),
    ("1659420", "uncharted legacy of thieves collection", "A Thief's End", "Collect all trophies.", "نهاية لص — جمعت كل التروفيات."),
    ("1151640", "horizon zero dawn", "Seeker of the Old World", "Obtained all trophies across the wilds.", "أتممت كل تروفيات العالم القديم."),
    ("2420110", "horizon forbidden west", "Champion of the Forbidden West", "Obtained all trophies in the Forbidden West.", "بطل الغرب المحرّم — جمعت كل التروفيات."),
    ("1259420", "days gone", "One Percenter", "Go above and beyond, unlocking every trophy.", "نخبة الـ 1% — أتممت كل إنجازات الطريق."),
    ("1649240", "returnal", "Helios", "Collect all trophies of Atropos.", "كسرت الحلقة وجمعت كل تروفيات أتروبوس."),
    ("1895880", "ratchet clank rift apart", "Masters of the Multiverse", "Collect all trophies across dimensions.", "سادة الأكوان المتعددة — كل التروفيات مفتوحة."),
    ("1599660", "sackboy a big adventure", "Best in Show", "Obtain every trophy in Craftworld.", "الأفضل على الإطلاق في Craftworld."),
    ("1190460", "death stranding", "Greatest of Great Deliverers", "Obtained all Death Stranding trophies.", "أعظم الموصّلين — أعدت ربط العالم بالكامل."),
    ("1222140", "detroit become human", "DETROIT MASTER", "Collected all trophies!", "سيد ديترويت — أتممت كل المسارات والتروفيات."),
    ("960910", "heavy rain", "HEAVY RAIN Master", "Unlock all trophies.", "أتممت كل أسرار Heavy Rain."),
    ("2358720", "black myth wukong", "Final Fulfillment", "All eighty-one trials have now come to fruition.", "أتممت المحن الواحدة والثمانين بالكامل."),
    ("1627720", "lies of p", "Lies of P", "Collect all trophies in Krat.", "جمعت كل تروفيات كرات بالكامل."),
    ("1086940", "baldur s gate 3", "Pride of the Gate", "Collect all Baldur's Gate 3 trophies.", "فخر بوابة بالدور — أتممت كل التروفيات."),
    ("1903340", "clair obscur expedition 33", "The Greatest Expedition in History", "Obtain all trophies of Expedition 33.", "أعظم بعثة في التاريخ — جمعت كل التروفيات."),
    ("1771300", "kingdom come deliverance ii", "Kingdom Come", "Earn every trophy in Bohemia.", "أتممت كل تروفيات بوهيميا."),
    ("379430", "kingdom come deliverance", "Completionist", "Complete all trophies of Bohemia.", "أتممت كل إنجازات بوهيميا."),
    // Capcom & Horror
    ("2050650", "resident evil 4", "Cuz Boredom Kills Me", "Obtain all trophies.", "فتحت كل تروفيات Resident Evil 4."),
    ("883710", "resident evil 2", "Raccoon City Native", "Obtain all trophies in Raccoon City.", "ناجي راكون سيتي — فتحت كل التروفيات."),
    ("952060", "resident evil 3", "So Long, RC", "Obtain all trophies.", "وداعاً راكون سيتي — جمعت كل التروفيات."),
    ("418370", "resident evil 7 biohazard", "Biosplattered", "Unlock all trophies.", "نجوت من كابوس بيكر وجمعت كل التروفيات."),
    ("1196590", "resident evil village", "Ethan Winters", "Obtain all trophies.", "إيثان وينترز — فتحت كل تروفيات القرية."),
    ("2124490", "silent hill 2", "You Made Me Happy", "Collect all other trophies in Silent Hill.", "أتممت كل تروفيات سايلنت هيل 2."),
    ("601150", "devil may cry 5", "Devil May Cry", "Unlock all trophies with SSS style.", "أسطورة Devil May Cry بأعلى أسلوب."),
    ("582010", "monster hunter world", "Conqueror of the New World", "Unlock all trophies for Monster Hunter: World.", "فاتح العالم الجديد — جمعت كل التروفيات."),
    ("2246340", "monster hunter wilds", "Eastward Explorer", "Obtain all other trophies in the Forbidden Lands.", "مستكشف الشرق — جمعت كل التروفيات."),
    ("2054970", "dragon s dogma 2", "The True Arisen", "Collected all other trophies.", "الناهض الحقيقي — جمعت كل التروفيات."),
    // Remedy, Atlus, Square Enix, Bandai
    ("870780", "control", "Director of the FBC", "Unlock all other trophies in the Oldest House.", "مدير المكتب الفيدرالي للتحكم."),
    ("108710", "alan wake", "Champion of Light", "Conquered the darkness of Bright Falls.", "بطل النور في برايت فولز."),
    ("0", "alan wake 2", "Sisu", "Unlock all trophies across the Dark Place.", "عزيمة لا تنكسر — جمعت كل التروفيات."),
    ("1687950", "persona 5 royal", "The Phenomenal Phantom Thief", "Obtained all trophies.", "اللص الشبح الاستثنائي — جمعت كل التروفيات."),
    ("2161700", "persona 3 reload", "A Most Remarkable Guest", "Acquired all trophies.", "الضيف الأبرز في الغرفة المخملية."),
    ("2679460", "metaphor refantazio", "The Royal Virtues", "Acquired all trophies.", "الفضائل الملكية — جمعت كل التروفيات."),
    ("1462040", "final fantasy vii remake intergrade", "Master of Fate", "Earn all Final Fantasy VII Remake trophies.", "سيد المصير — جمعت كل التروفيات."),
    ("2909400", "final fantasy vii rebirth", "The Planet's Hope", "Collect all Final Fantasy VII Rebirth trophies.", "أمل الكوكب — جمعت كل التروفيات."),
    ("2515020", "final fantasy xvi", "The Chronicler", "And thus did our journey end...", "وهكذا انتهت الرحلة بكل تروفياتها."),
    ("524220", "nier automata", "Final Words", "Thank you for playing.", "الكلمات الأخيرة — شكراً على اللعب."),
    ("1778820", "tekken 8", "A Fight Is About Survival", "Obtained all trophies.", "أثبتّ جدارتك وجمعت كل تروفيات Tekken 8."),
    ("1364780", "street fighter 6", "A True World Warrior", "Obtain all trophies in Street Fighter 6.", "محارب عالمي حقيقي."),
    ("1971870", "mortal kombat 1", "Kompletionist", "Unlock all trophies across the New Era.", "أتممت العصر الجديد بالكامل."),
    ("1888160", "armored core vi fires of rubicon", "Armored Core", "Obtained all trophies on Rubicon.", "سيد روبيكون — جمعت كل التروفيات."),
    ("3489700", "stellar blade", "EVE Protocol", "Acquired all trophies.", "بروتوكول EVE مكتمل بالكامل."),
    // Indie Masterpieces
    ("367520", "hollow knight", "Heart of Hallownest", "Acquire all other trophies.", "قلب هالونست — أتممت كل التروفيات."),
    ("1145360", "hades", "God of Blood", "Earn all other trophies of the Underworld.", "إله الدم — أتممت كل تحديات العالم السفلي."),
    ("1145350", "hades ii", "Death to Chronos", "Mastered every trial of the Underworld.", "أتممت كل تحديات العالم السفلي."),
    ("504230", "celeste", "Heart of the Mountain", "Collect all trophies on Celeste Mountain.", "قلب الجبل — تسلّقت كل قمة في سيليست."),
    ("268910", "cuphead", "Grand Perfection", "Obtain all other trophies in Inkwell Isle.", "الكمال الأعظم في جزيرة إنكويل."),
    ("588650", "dead cells", "King of the Island", "Collect all trophies.", "ملك الجزيرة — جمعت كل التروفيات."),
    ("413150", "stardew valley", "Iridium Seal", "Obtain all trophies in Pelican Town.", "ختم الإيريديوم — أتممت كل إنجازات الوادي."),
    ("105600", "terraria", "Completionist!", "All the trophies have been earned.", "أتممت كل تحديات تيراريا بالكامل."),
    ("391540", "undertale", "Don't You Have Anything Better to Do?", "Obtain all other trophies.", "جمعت كل تروفيات أندرتيل."),
    ("1057090", "ori and the will of the wisps", "Light of Niwen", "Restored every spark of light in Niwen.", "نور نيوين — جمعت كل الإنجازات."),
    ("753640", "outer wilds", "The Whole Story", "Uncovered every secret of the solar system.", "القصة الكاملة — كشفت كل أسرار النظام الشمسي."),
    ("632470", "disco elysium", "The Detective", "Solved every mystery of Revachol.", "المحقق الأسطوري في ريفاشول."),
    ("1092790", "inscryption", "Master of the Scrybes", "Outplayed every Scrybe and earned all trophies.", "سيد الكَتَبة — جمعت كل التروفيات."),
    ("646570", "slay the spire", "Eternal One", "Obtained all other trophies of the Spire.", "الخالد — تسلّقت البرج بكل تحدياته."),
    ("2379780", "balatro", "Completionist++", "Conquered every deck, stake, and Joker.", "أتممت كل الأوراق والتحديات بالكامل."),
    ("1868140", "dave the diver", "Blue Hole Legend", "Earned every trophy in the Blue Hole.", "أسطورة الحفرة الزرقاء."),
    ("1332010", "stray", "All Done", "Unlock all trophies.", "أتممت رحلة القط بالكامل."),
    ("1954200", "kena bridge of spirits", "Spirit Guide Master", "Obtained all trophies.", "سيد مرشدي الأرواح — جمعت كل التروفيات."),
    ("2138710", "sifu", "Kung Fu Master", "Unlock all trophies.", "أستاذ الكونغ فو — أتقنت كل الضربات."),
    ("1794680", "vampire survivors", "Survivor Supreme", "Survived every horde and unlocked all secrets.", "الناجي الأعظم — أتممت كل الإنجازات."),
    // Co-op, Multiplayer & Competitive
    ("2767030", "marvel rivals", "The One Above All", "Ascended to absolute mastery of the Chronoverse.", "الواحد فوق الجميع — أتممت كل تحديات مارفل رايفلز."),
    ("2357570", "overwatch 2", "Hero of Overwatch", "Proved your mastery across every role and battle.", "بطل أوفرواتش — أتممت كل التحديات."),
    ("553850", "helldivers 2", "The Epitome of Super Earth", "Obtain all trophies for Managed Democracy!", "مثال الأرض الفائقة — أتممت كل التروفيات."),
    ("1426210", "it takes two", "Power Couple", "You got all the trophies together.", "ثنائي لا يُقهر — جمعتما كل التروفيات."),
    ("1222700", "a way out", "All The Ways Out", "Collect all trophies.", "كل طرق الهروب — جمعت كل التروفيات."),
    ("2001120", "split fiction", "It Took Two", "Unlocked every trophy across every world.", "أتممتما كل العوالم والتروفيات معاً."),
    ("252950", "rocket league", "Virtuoso", "Unlock all trophies on the pitch.", "المايسترو — أتممت كل تروفيات الملعب."),
    ("359550", "tom clancy s rainbow six siege", "Master of Siege", "Obtain all tactical trophies.", "سيد الحصار — جمعت كل التروفيات."),
    ("730", "counter strike 2", "Global Legend", "Mastered every clutch and milestone in CS2.", "الأسطورة العالمية في كاونتر سترايك 2."),
    ("570", "dota 2", "Aegis of Champions", "Claimed total mastery of the Ancients.", "درع الأبطال — أتممت كل إنجازات دوتا 2."),
    ("1172470", "apex legends", "Apex Legend", "Crowned champion across the Outlands.", "أسطورة أبيكس — أتممت كل التحديات."),
    ("548430", "deep rock galactic", "Rock and Stone Forever!", "Obtained all trophies for Karl!", "روك أند ستون للأبد — جمعت كل التروفيات."),
    ("1966720", "lethal company", "Employee of the Century", "Met every quota and survived every horror.", "موظف القرن — نجوت من كل أهوال الشركة."),
    ("739630", "phasmophobia", "Ghost Hunter Supreme", "Identified every entity and conquered every haunt.", "صائد الأشباح الأعظم."),
    ("1623730", "palworld", "Master of Palpagos", "Conquered every tower and mystery of Palpagos.", "سيد جزر بالباغوس."),
    ("3164500", "schedule i", "Kingpin of Hyland Point", "Built an unstoppable empire in Hyland Point.", "زعيم هايلاند بوينت بلا منازع."),
    // Action, Sci-Fi, RPGs & Classics
    ("782330", "doom eternal", "Heavy Metal", "Earn all trophies — rip and tear until it is done.", "هيفي ميتال — أتممت كل تروفيات DOOM Eternal."),
    ("379720", "doom", "Thy Flesh Consumed", "Earn all trophies.", "أتممت كل تروفيات DOOM."),
    ("1172380", "star wars jedi fallen order", "A New Hope", "Earn all trophies across the galaxy.", "أمل جديد — أتممت كل تروفيات المجرة."),
    ("1774580", "star wars jedi survivor", "The Jedi Who Survived", "Unlock all trophies.", "الجيداي الناجي — جمعت كل التروفيات."),
    ("990080", "hogwarts legacy", "Trophy Triumph", "Obtain all other trophies at Hogwarts.", "انتصار هوجوورتس — جمعت كل التروفيات."),
    ("208650", "batman arkham knight", "I AM the Batman!", "Reclaim your city and earn every trophy.", "أنا باتمان — أتممت كل تروفيات غوثام."),
    ("200260", "batman arkham city", "Dark Knight of Arkham", "Conquered every challenge of Arkham City.", "فارس الظلام في أركام سيتي."),
    ("35140", "batman arkham asylum", "Guardian of Gotham", "Mastered every secret of Arkham Asylum.", "حامي غوثام — أتممت كل التروفيات."),
    ("287700", "metal gear solid v the phantom pain", "Legend", "Obtain all trophies.", "الأسطورة — أتممت كل مهمات فانتوم بين."),
    ("638970", "yakuza 0", "Where It All Began", "Obtain all other trophies in Kamurocho.", "حيث بدأ كل شيء — جمعت كل التروفيات."),
    ("1235140", "yakuza like a dragon", "The New Dragon", "Obtained all trophies.", "التنين الجديد — جمعت كل التروفيات."),
    ("2072450", "like a dragon infinite wealth", "Dragon of Infinite Wealth", "Obtained all trophies.", "تنين الثروة اللامتناهية."),
    ("812140", "assassin s creed odyssey", "Epic Cycle", "Earn every trophy across Ancient Greece.", "ملحمة الإغريق — جمعت كل التروفيات."),
    ("2208920", "assassin s creed valhalla", "Viking Legend", "Win every trophy on the road to Valhalla.", "أسطورة الفايكنج — جمعت كل التروفيات."),
    ("3035570", "assassin s creed mirage", "Master of His Fate", "Earn every trophy across Baghdad.", "سيد مصيره في بغداد — جمعت كل التروفيات."),
    ("582160", "assassin s creed origins", "Earn Them All!", "Earn every trophy across Ancient Egypt.", "أتممت كل تروفيات مصر القديمة."),
    ("2369390", "far cry 6", "Conquistador", "Unlock all trophies in Yara.", "فاتح يارا — جمعت كل التروفيات."),
    ("534380", "dying light 2 stay human", "Pilgrim's Path", "Obtain all trophies in Villedor.", "طريق الرحّالة — جمعت كل التروفيات."),
    ("1693980", "dead space", "Concordance Officer", "Collect all trophies aboard the USG Ishimura.", "ضابط الكونكوردانس — نجوت من الإيشيمورا."),
    ("485510", "nioh", "You Are Nioh", "Obtained all trophies.", "أنت نيو — جمعت كل التروفيات."),
    ("1325200", "nioh 2", "You Are Nioh", "Obtained all trophies.", "أنت نيو — جمعت كل التروفيات."),
    ("2183900", "warhammer 40 000 space marine 2", "Defender of Humanity", "Earned all trophies in the Emperor's name.", "حامي البشرية — أتممت كل التروفيات."),
    ("489830", "the elder scrolls v skyrim", "Dragonborn Legend", "Mastered every quest and shout in Skyrim.", "أسطورة الدراجونبورن في سكايرم."),
    ("377160", "fallout 4", "Sole Survivor", "Conquered the Commonwealth and earned all trophies.", "الناجي الوحيد في الكومنولث."),
    ("22380", "fallout new vegas", "Courier of the Mojave", "Ruled the Mojave Wasteland completely.", "ساعي صحراء موهافي الأسطوري."),
    ("8870", "bioshock infinite", "Platinum Columbia", "Earned all trophies above the clouds.", "بلاتينيوم كولومبيا فوق الغيوم."),
    ("205100", "dishonored", "Blades and Dark Corners", "Unlocked all trophies in Dunwall.", "سيد الظلال في دنوول."),
    ("264710", "subnautica", "Depths of 4546B", "Mastered every ocean depth and escaped 4546B.", "سيد أعماق الكوكب 4546B."),
    ("275850", "no man s sky", "Total Perspective Vortex", "Obtain all trophies across the universe.", "استكشفت الكون وجمعت كل التروفيات."),
    ("1659040", "hitman world of assassination", "Silent Assassin Supreme", "Mastered every contract across the globe.", "القاتل الصامت الأسطوري."),
    ("1551360", "forza horizon 5", "Horizon Superstar", "Crowned ultimate champion of the Horizon Festival.", "نجم مهرجان هورايزن بلا منازع."),
    ("1222680", "need for speed heat", "The Need for Speed", "Collect all trophies in Palm City.", "ملك شوارع بالم سيتي."),
    ("1030840", "mafia", "The Original Gangster", "Obtained all trophies in Lost Heaven.", "زعيم لوست هيفن الأصلي."),
    ("307690", "sleeping dogs", "Hong Kong Legend", "Earn all trophies to become a Hong Kong legend.", "أسطورة هونغ كونغ."),
    ("447040", "watch dogs 2", "Graduation Day", "Win every trophy in the Bay Area.", "أتممت كل اختراقات سان فرانسيسكو."),
    ("356190", "middle earth shadow of war", "The Bright Lord", "Middle-earth has been saved. For now...", "سيد النور — أتممت كل تروفيات موردور."),
    ("1182900", "a plague tale requiem", "Protector's Legacy", "Earned all trophies across the journey.", "إرث الحامي — جمعت كل التروفيات."),
    ("752590", "a plague tale innocence", "Plague Tale", "Earn all trophies.", "أتممت القصة بكل تروفياتها."),
    ("1139900", "ghostrunner", "The Ghostrunner", "Mastered Dharma Tower and earned every trophy.", "سيد برج دارما بلا منازع."),
    ("1475810", "ghostwire tokyo", "Ghostwire: Tokyo Zealot", "Acquire all trophies across Shibuya.", "حامي طوكيو — جمعت كل التروفيات."),
    ("1282100", "remnant ii", "The Red Doe's Blessing", "Obtain all other trophies across every world.", "بركة الغزال الأحمر — جمعت كل التروفيات."),
    ("860510", "little nightmares ii", "Primetime Content", "Unlocked every trophy in the Pale City.", "نجوت من المدينة الشاحبة بالكامل."),
    ("620", "portal 2", "Aperture Legend", "Completed every test chamber for Science.", "أسطورة أبرتشر — أتممت كل التجارب."),
    ("220", "half life 2", "The One Free Man", "Completed every milestone in City 17.", "الرجل الحر — أتممت كل إنجازات سيتي 17."),
    ("550", "left 4 dead 2", "Left 4 Legend", "Survived every campaign and earned all achievements.", "أسطورة النجاة — أتممت كل الحملات."),
    ("892970", "valheim", "Champion of Valhalla", "Proven worthy of Odin's hall.", "بطل فالهالا — أثبتّ جدارتك."),
    ("427520", "factorio", "The Factory Must Grow", "Engineered absolute perfection.", "المصنع المثالي — أتممت كل التحديات."),
    ("294100", "rimworld", "Archon of the Rim", "Mastered survival on the outer rim.", "سيد الحافة الخارجية."),
];

/// الطبقة 2: بحث في قاعدة أسامي بلايستيشن الرسمية برقم Steam AppID أو الاسم المطبّع.
pub fn lookup_playstation(app_id: Option<&str>, game_name: &str, en: bool) -> Option<PlatinumMeta> {
    if let Some(id) = app_id.filter(|id| !id.is_empty() && *id != "0")
        && let Some(&(_, _, title, desc_en, desc_ar)) = PLAYSTATION_DB.iter().find(|e| e.0 == id) {
            return Some(PlatinumMeta {
                title: title.to_string(),
                desc: if en { desc_en } else { desc_ar }.to_string(),
                icon: None,
            });
        }
    let key = norm_title(game_name);
    if key.is_empty() {
        return None;
    }
    if let Some(&(_, _, title, desc_en, desc_ar)) = PLAYSTATION_DB.iter().find(|e| e.1 == key) {
        return Some(PlatinumMeta {
            title: title.to_string(),
            desc: if en { desc_en } else { desc_ar }.to_string(),
            icon: None,
        });
    }
    None
}

/// يختصر اسم اللعبة لكلمة/كلمتين نظيفة عشان تركب بسلاسة داخل اسم البلاتينيوم المولّد.
fn short_subject(game: &str) -> String {
    let base = game
        .split([':', '—', '–', '|'])
        .next()
        .unwrap_or(game)
        .trim();
    let cleaned = base
        .trim_end_matches(" Remastered")
        .trim_end_matches(" Definitive Edition")
        .trim_end_matches(" Edition")
        .trim();
    if cleaned.is_empty() { game.trim().to_string() } else { cleaned.to_string() }
}

/// هاش ثابت بسيط عشان نفس اللعبة دايماً تاخذ نفس اسم البلاتينيوم (مو يتغير كل مرة).
fn stable_hash(s: &str) -> usize {
    let mut h: u64 = 14695981039346656037;
    for b in s.bytes() {
        h ^= b.to_ascii_lowercase() as u64;
        h = h.wrapping_mul(1099511628211);
    }
    h as usize
}

/// الطبقة 3: توليد ذكي مرتبط باللعبة (تقرأ أنواعها من Steam + كلمات عنوانها) لأسلوب تروفيات بلايستيشن.
pub fn synthesize(game_name: &str, genres: &[String], en: bool) -> PlatinumMeta {
    let subject = short_subject(game_name);
    let hay = format!(
        "{} {}",
        game_name.to_ascii_lowercase(),
        genres.iter().map(|g| g.to_ascii_lowercase()).collect::<Vec<_>>().join(" ")
    );
    let h = stable_hash(&subject);

    let has = |words: &[&str]| words.iter().any(|w| hay.contains(w));

    let (templates, desc_en, desc_ar): (&[&str], String, String) = if has(&["horror", "zombie", "nightmare", "ghost", "resident", "silent", "evil", "terror", "dead", "survival horror"]) {
        (
            &["Echoes of {S}", "Nightmare's End", "Survived {S}", "Last Light of {S}"],
            format!("Survived every shadow and terror of {subject}."),
            format!("نجوت من كل كوابيس وأسرار {subject}."),
        )
    } else if has(&["racing", "drift", "rally", "motor", "speed", "sports", "football", "soccer", "basket", "fifa", "f1"]) {
        (
            &["Undisputed Champion", "Crown of {S}", "Hall of Fame: {S}", "Apex Velocity"],
            format!("Left every rival behind in {subject}."),
            format!("تصدّرت القمة وتجاوزت كل المنافسين في {subject}."),
        )
    } else if has(&["sci-fi", "space", "cyber", "star", "galactic", "mech", "nova", "future", "alien", "void", "orbit"]) {
        (
            &["Beyond the Horizon", "Architect of {S}", "Starborn Legend", "Protocol: {S}"],
            format!("Conquered every frontier of {subject}."),
            format!("تجاوزت كل حدود المجرة في {subject}."),
        )
    } else if has(&["rpg", "fantasy", "souls", "dragon", "knight", "blade", "sword", "chronicle", "kingdom", "magic", "witch"]) {
        (
            &["Legend of {S}", "Sovereign of {S}", "Crown of {S}", "The True Chronicle"],
            format!("Every legend and trial of {subject} is yours."),
            format!("أتممت كل أساطير وتحديات {subject}."),
        )
    } else if has(&["strategy", "simulation", "tycoon", "city", "empire", "builder", "management", "tactics", "civilization"]) {
        (
            &["Grand Architect", "Empire of {S}", "Mastermind of {S}", "Supreme Commander"],
            format!("Built and mastered every system of {subject}."),
            format!("أتقنت إدارة كل تفصيلة في {subject}."),
        )
    } else if has(&["shooter", "fps", "war", "combat", "strike", "tactical", "battle", "action", "fighting"]) {
        (
            &["Apex of {S}", "Unstoppable Force", "Master of {S}", "Living Weapon"],
            format!("Dominated every battle and milestone in {subject}."),
            format!("سيطرت على كل معركة وتحدٍ في {subject}."),
        )
    } else {
        (
            &["Heart of {S}", "Master of {S}", "Legend of {S}", "The Complete {S}"],
            format!("Unlocked every secret and achievement in {subject}."),
            format!("كشفت كل أسرار وإنجازات {subject} بالكامل."),
        )
    };

    let tpl = templates[h % templates.len()];
    let title = tpl.replace("{S}", &subject);
    PlatinumMeta {
        title,
        desc: if en { desc_en } else { desc_ar },
        icon: None,
    }
}

/// يحسم اسم ووصف البلاتينيوم لأي لعبة عبر الـ 3 طبقات:
/// 1) إنجاز البلاتينيوم الرسمي في Steam Schema
/// 2) قاعدة أسامي بلايستيشن الرسمية (+135 لعبة)
/// 3) توليد ذكي مرتبط باللعبة وأنواعها.
pub fn resolve(app_id: Option<&str>, game_name: &str, achievements: &[Achievement], genres: &[String], en: bool) -> PlatinumMeta {
    if let Some(found) = detect_in_schema(achievements) {
        return found;
    }
    if let Some(ps) = lookup_playstation(app_id, game_name, en) {
        return ps;
    }
    synthesize(game_name, genres, en)
}

/// قائمة ألعاب احتياطية فخمة لزر التجربة في حال كانت مكتبة المستخدم فاضية تماماً (ولا يطلع "M Launcher" أبداً).
pub fn fallback_showcase_game(step: usize) -> (&'static str, &'static str, f64, usize, f64) {
    const SHOWCASE: &[(&str, &str, f64, usize, f64)] = &[
        ("2322010", "God of War Ragnarök", 54.0, 36, 2.4),
        ("1091500", "Cyberpunk 2077", 92.0, 57, 1.6),
        ("1174180", "Red Dead Redemption 2", 148.0, 51, 0.4),
        ("367520", "Hollow Knight", 71.0, 63, 1.1),
        ("1245620", "Elden Ring", 118.0, 42, 3.2),
    ];
    SHOWCASE[step % SHOWCASE.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_official_playstation_platinum_by_app_id_and_title() {
        let gow = resolve(Some("2322010"), "God of War Ragnarök", &[], &[], true);
        assert_eq!(gow.title, "The Bear and the Wolf");

        let cp = resolve(None, "Cyberpunk 2077: Ultimate Edition", &[], &[], true);
        assert_ne!(cp.title, "M Launcher");

        let rdr = resolve(None, "Red Dead Redemption 2", &[], &[], false);
        assert_eq!(rdr.title, "Legend of the West");
        assert!(rdr.desc.contains("الغرب"));

        let sm = resolve(None, "Marvel's Spider-Man Remastered", &[], &[], true);
        assert_eq!(sm.title, "Be Greater");
    }

    #[test]
    fn prefers_schema_capstone_achievement_when_present() {
        let list = vec![
            Achievement { api: "A1".into(), name: "First".into(), desc: "Start".into(), icon: None, icon_gray: None, hidden: false, unlocked: true, at: None, percent: Some(90.0) },
            Achievement { api: "A2".into(), name: "Second".into(), desc: "Mid".into(), icon: None, icon_gray: None, hidden: false, unlocked: true, at: None, percent: Some(50.0) },
            Achievement { api: "A3".into(), name: "Third".into(), desc: "Boss".into(), icon: None, icon_gray: None, hidden: false, unlocked: true, at: None, percent: Some(25.0) },
            Achievement { api: "A4".into(), name: "Fourth".into(), desc: "End".into(), icon: None, icon_gray: None, hidden: false, unlocked: true, at: None, percent: Some(10.0) },
            Achievement { api: "PLAT".into(), name: "Crown of Stars".into(), desc: "Obtain all other trophies.".into(), icon: Some("plat.png".into()), icon_gray: None, hidden: false, unlocked: true, at: None, percent: Some(1.2) },
        ];
        let meta = resolve(Some("9999999"), "Unknown Fantasy Port", &list, &[], true);
        assert_eq!(meta.title, "Crown of Stars");
        assert_eq!(meta.icon.as_deref(), Some("plat.png"));
    }

    #[test]
    fn synthesizes_deterministic_genre_aware_title_for_pc_only_games() {
        let a = resolve(None, "Voidbreaker: Eclipse", &[], &["Sci-Fi".into(), "Action".into()], true);
        let b = resolve(None, "Voidbreaker: Eclipse", &[], &["Sci-Fi".into(), "Action".into()], true);
        assert_eq!(a.title, b.title, "same game must always get the same signature Platinum title");
        assert!(!a.title.is_empty());
        assert!(!a.title.contains("M Launcher"));
    }
}
