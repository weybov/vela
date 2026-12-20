(() => {
  const HAVE = new Set('ad ae al am ar at au az ba bd be bg bh bo br by ca ch cl cn co cr cy cz de dk do dz ec ee eg es fi fr gb ge gr gt hk hr hu id ie il in iq ir is it jo jp ke kg kh kr kw kz la lb li lk lt lu lv ma mc md me mg mk mn mo mt mx my ng nl no np nz om pa pe ph pk pl pt py qa ro rs ru sa se sg si sk th tj tm tn tr tw ua us uy uz ve vn za'.split(' '));
  const NAMES = {
    nl: 'нидерланды|голландия|амстердам|netherlands|holland|amsterdam', de: 'германия|франкфурт|germany|deutschland|frankfurt',
    fi: 'финляндия|хельсинки|finland|helsinki', ee: 'эстония|таллин|estonia|tallinn', lv: 'латвия|рига|latvia|riga',
    lt: 'литва|вильнюс|lithuania|vilnius', pl: 'польша|варшава|poland|warsaw', se: 'швеция|стокгольм|sweden|stockholm',
    no: 'норвегия|осло|norway|oslo', dk: 'дания|копенгаген|denmark|copenhagen', fr: 'франция|париж|марсель|france|paris|marseille',
    gb: 'великобритания|англия|лондон|united kingdom|great britain|england|london|uk', ie: 'ирландия|дублин|ireland|dublin',
    us: 'сша|америка|нью-йорк|united states|usa|new york|los angeles|miami', ca: 'канада|торонто|canada|toronto',
    ch: 'швейцария|цюрих|switzerland|zurich', at: 'австрия|вена|austria|vienna', be: 'бельгия|belgium', lu: 'люксембург|luxembourg',
    cz: 'чехия|прага|czechia|czech|prague', sk: 'словакия|slovakia', si: 'словения|slovenia', hr: 'хорватия|croatia',
    tr: 'турция|стамбул|turkey|türkiye|istanbul', kz: 'казахстан|алматы|астана|kazakhstan|almaty|astana',
    ru: 'россия|москва|санкт-петербург|russia|moscow', ua: 'украина|киев|ukraine|kyiv', by: 'беларусь|минск|belarus|minsk',
    ge: 'грузия|тбилиси|georgia|tbilisi', am: 'армения|ереван|armenia|yerevan', az: 'азербайджан|баку|azerbaijan|baku',
    ae: 'оаэ|эмираты|дубай|uae|dubai|emirates', il: 'израиль|israel', in: 'индия|india|mumbai', sg: 'сингапур|singapore',
    hk: 'гонконг|hong kong', tw: 'тайвань|taiwan', jp: 'япония|токио|japan|tokyo', kr: 'корея|сеул|korea|seoul', vn: 'вьетнам|vietnam',
    th: 'таиланд|thailand', id: 'индонезия|indonesia', my: 'малайзия|malaysia', cn: 'китай|china', es: 'испания|мадрид|spain|madrid',
    it: 'италия|милан|italy|milan', pt: 'португалия|лиссабон|portugal|lisbon', gr: 'греция|greece', cy: 'кипр|cyprus',
    ro: 'румыния|romania', bg: 'болгария|bulgaria', hu: 'венгрия|hungary', rs: 'сербия|белград|serbia|belgrade',
    md: 'молдова|молдавия|moldova', al: 'албания|albania', is: 'исландия|iceland', au: 'австралия|australia', nz: 'новая зеландия|new zealand',
    br: 'бразилия|brazil', ar: 'аргентина|argentina', mx: 'мексика|mexico', cl: 'чили|chile', za: 'юар|south africa', eg: 'египет|egypt',
    uz: 'узбекистан|ташкент|uzbekistan', kg: 'киргизия|кыргызстан|kyrgyzstan',
  };
  const RULES = Object.entries(NAMES).map(([c, w]) => [c, new RegExp(`(?:^|[^\\p{L}])(?:${w})(?![\\p{L}])`, 'iu')]);
  const GLOBE = '<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c3 3.5 3 14.5 0 18M12 3c-3 3.5-3 14.5 0 18"/>';
  window.countryOf = (name) => {
    const m = /[\u{1F1E6}-\u{1F1FF}]{2}/u.exec(name || '');
    if (m) {
      const code = [...m[0]].map((c) => String.fromCharCode(c.codePointAt(0) - 0x1F1E6 + 97)).join('');
      if (HAVE.has(code)) return code;
    }
    for (const [c, re] of RULES) if (re.test(name || '')) return c;
    return null;
  };
  window.plainName = (name) => (name || '').replace(/[\u{1F1E6}-\u{1F1FF}]{2}/gu, '').replace(/^[\s|·•\-–—]+/, '').replace(/\s{2,}/g, ' ').trim() || name;
  window.flagHtml = (name) => {
    const c = countryOf(name);
    return c ? `<img class="w-flag" src="flags/${c}.svg" alt="">` : `<span class="w-flag none"><svg class="i" viewBox="0 0 24 24">${GLOBE}</svg></span>`;
  };
})();
