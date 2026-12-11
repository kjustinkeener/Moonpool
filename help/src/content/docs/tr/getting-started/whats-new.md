---
title: "Moonpool sürüm notları ve son değişiklikler"
description: "Son Moonpool sürümlerinde nelerin değiştiğini, çalıştırmak için gereksinimleri ve GitHub'daki tam sürüm notlarını nerede bulacağınızı görün."
---

Her sürümün tam notları projenin
[Sürümler sayfasında](https://github.com/kjustinkeener/Moonpool/releases) bulunur. Bu yardım
Moonpool'un içinde gelir, bu yüzden her zaman çalıştırdığınız sürümü anlatır. Moonpool
kendini günceller; bkz. [Güncelleme](/tr/data/updating/).

## 0.3.32

- Düzeltildi: bir fare düğmesi veya Windows tuşu basılıyken pencere hareket ederse (örneğin Win+D) kayıtlı ekran köşesi unutulabiliyordu. Artık yalnızca sürükleme, boyutlandırma veya Win+ok tuşları değiştirir.

## 0.3.31

- Pencere sürüklerken ekran kenarlarına yapışır, bıraktığınız kenarı veya köşeyi hatırlar ve yeniden başlatma ya da boyut değişikliğinden sonra oraya döner. Her zaman ekranın içinde kalır.
- Düzeltildi: pencereyi tepsiden göstermek onu ortaya taşıyabiliyor ve kayıtlı konum kayboluyordu.

## 0.3.30

- Düzeltildi: güncelleme veya kurulumdan sonra Moonpool’un başlattığı uygulamalar onun WebView2 veri klasörünü devralabiliyor ve WebView2 uygulamaları açılmıyordu.

## 0.3.29

- Oturum açınca Moonpool'u başlat: genel ayar ve uygulama başına gecikmeli Başlat sekmesi.
- Keep running: gecikme ve sınırlı yeniden başlatma ilkesi (asla, hatada, her zaman) ve takılan uygulamayı yeniden başlatan sağlık denetimleri.
- Run when: bir uygulamayı her N dakikada veya belirli saatlerde zamanla; isteğe bağlı olarak kaçırılan çalıştırmayı telafi et.
- Çökme, başarısız sağlık denetimi veya vazgeçilen yeniden başlatma için masaüstü bildirimleri.
- Uygulama başına Geçmiş sekmesi başlatma, durdurma, çıkış, yeniden başlatma ve sağlık olaylarını kaydeder; yeniden başlatmalarda korunur.
- Düzenleme paneli artık sekmeler ve arama içeriyor.
- Yeni ayar: terminal geri kaydırma satırı (varsayılan 10.000).
- MCP sunucusu geçmişi okuyabilir ve uygulamaları düzenleyebilir; list_apps yeniden başlatma ve sağlık durumunu gösterir.

## 0.3.28

- apps.json artık her uygulamayı kendi grubunun içinde listeliyor. Eski dosyalar otomatik olarak dönüştürülür ve özgün dosya apps.json.pre-groups olarak saklanır.
- Grupları yeniden sıralamak için kenar çubuğunda bir grup başlığını sürükleyin. Klavyede Alt+Yukarı ve Alt+Aşağı aynı işi yapar.
- Gruplar boş olabilir. Kenar çubuğu menüsünden Yeni grup'u kullanın, boş bir grupta ise Grubu sil'i kullanın.

## 0.3.27

- Teşekkür kartının kapatma düğmesi artık sade bir x olarak görünüyor.

## 0.3.26

- Güncelleme bildirimi artık kenar çubuğunun üstünde duruyor ve yıldız kartı o kaybolana kadar bekliyor. Yıldız kartı, açılıştan sonra 10 dakikalık kullanımın ardından görünür; yalnızca pencerenin görünür olduğu süre sayılır.
- Yıldız teşekkür kartında artık bir kapatma düğmesi var.

## 0.3.23

- Yıldız kartındaki mesaj artık daha parlak ve okunması daha kolay.

## 0.3.22

- **Star Supporter temaları.** Küçük bir kart bir kez GitHub yıldızı ister. Yıldız verdiğinizi belirttiğinizde tema tarayıcısında dokuz yeni Star Supporter teması açılır.
- Satırdaki kalem düğmesi kaldırıldı. Yeniden adlandırma, Simge belirleme ve diğerleri artık simgeli sağ tık menüsünde.

## 0.3.21

- **Daha hızlı durum.** Uygulama simgeleri bir uygulama başlar başlamaz veya durur durmaz değişir, bir web uygulamasını durdurmak artık yaklaşık bir saniye beklemez ve durum denetimleri durdurulmuş her web uygulaması için artık yavaşlamaz.
- Tıkladığınız başlatma, durdurma veya yeniden başlatma düğmesi işlem bitene kadar yanıp söner.

## 0.3.20

- **Daha güvenli güncellemeler ve kurulumlar.** Güncelleme ve kaldırma yalnızca kurulu kopyada çalışır, başarısız bir güncelleme geri alınır ve daha yeni bir kurulu Moonpool üzerine yazılmak yerine açılması önerilir.
- Hakkında bölümü artık bir güncelleme denetiminin veya kurulumun neden başarısız olduğunu söyler.

## 0.3.19

- **Bir Moonpool MCP sunucusu çalışırken yeniden yükleme çalışıyor.**
- Kısayol, OneDrive taşımış olsa bile gerçek masaüstünüze gelir ve oluşturulamayan bir kısayol
  artık kurulumu durdurmaz.

## 0.3.18

- **Güncelleme artık "Erişim engellendi" hatasıyla başarısız olmuyor**; önceki güncellemeden
  önce başlatılmış bir Moonpool MCP sunucusu hâlâ çalışıyor olsa bile.

## 0.3.17

- **14 dilde yardım.** Yardım, Moonpool'un dilinde açılır: İngilizce, Almanca, İspanyolca,
  Fransızca, İtalyanca, Felemenkçe, Lehçe, Brezilya Portekizcesi, Rusça, Türkçe, Japonca, Korece
  ve Basitleştirilmiş ile Geleneksel Çince.
- **Yeni kılavuzlar ve destek sayfaları:** geliştirme sunucuları, bağlantı noktaları, oturum
  açılışında başlatma, MCP ajanları, Python betikleri ve sık görülen hata iletileri.
- **`mcpProcessName`.** Bir uygulamanın MCP sunucusunun işlem adı için joker karakterli desen;
  farklı adla çalışan sunucular içindir. Bkz. [mcpProcessName](/tr/apps/fields/#mcpprocessname).
- **macOS artık desteklenmiyor.** macOS sürümü yok. Windows ve Linux için bir şey değişmiyor.

## 0.3.16

- **Aynı anda birden çok Moonpool.** Kurulu Moonpool ve istediğiniz sayıda taşınabilir kopya,
  klasör başına bir tane olmak üzere yan yana çalışabilir; her birinin kendi uygulamaları,
  sistem tepsisi simgesi ve denetim kanalı vardır. Bkz.
  [Taşınabilir mod](/tr/data/portable-mode/#aynı-anda-birkaç-kopya).
- **Tema tarayıcısı.** Her biri kendi renkleriyle önizlenen 68 tema. Bkz.
  [Temalar, dil ve saydamlık](/tr/using/themes-and-language/).
- **Çalıştırılabilir örnekler.** Yeni bir `apps.json`, hepsi olduğu gibi çalışan örnek
  uygulamalar içerir. Örnek panolar artık Moonpool ile güncellenen, uygulamaya ait bir
  `dashboards/examples` klasöründe durur. Bkz. [Örnek panolar](/tr/getting-started/example-dashboards/).
- **apps.json hataları gösterilir.** Kenar çubuğunun üstündeki bir şerit hatayı gösterir ve
  başarısız bir Yeniden yükle, son yüklenen listeyi korur. Bkz.
  [apps.json hata içerdiğinde](/tr/using/hub-window/#appsjson-hata-içerdiğinde).
- **Linux'ta denetim kanalı**, bir Unix soketi üzerinden, ayrıca `list` fiili. Bkz.
  [Denetim fiilleri](/tr/automation/control-verbs/).
- Hakkında penceresi ve uygulama düzenleyicisi tema ve dil değişikliklerini canlı olarak
  izler. **Moonpool'u kur...** menü öğesi Windows dışında gizlenir.

## 0.3.15

- Yeniden başlatılan bir uygulama önceki çıktısını, tarihli bir "yeniden başlatıldı"
  ayracıyla korur. Bkz. [Terminal sekmeleri](/tr/using/terminal-tabs/#yeniden-başlatma).
- Her uygulamanın kendi `cli-output` klasörü vardır, bu yüzden günlük temizleme başka bir
  uygulamanın günlüklerine asla dokunmaz.
- `killMode` ve `stopCommand` uygulama düzenleyicisinde yer alır. Bkz.
  [Durdurma ve yeniden başlatma](/tr/apps/stop-and-restart/).
- Başlatılan uygulamalar artık Moonpool'un kendi WebView2 profilini devralmaz.

## 0.3.14

- Oturum günlükleri, uygulama başına bir boyut sınırıyla oturumlar arasında saklanabilir. Bkz.
  [Günlükler](/tr/data/logs/).
- Ayarlar'da günlük klasörleri için Aç ve Kopyala düğmeleri.
- Yardım penceresinin başlık çubuğunda düzeltmeler.

## Gereksinimler

- WebView2 bulunan Windows 10 veya 11 (bkz. [Windows](/tr/platforms/windows/)).
- WebKitGTK 4.1 ve bir AppIndicator kitaplığı bulunan Linux (bkz. [Linux](/tr/platforms/linux/)).
