# ESP32-SSD1306

让esp32当http server，oled显示屏记录访问次数，使用rust实现

## 前置安装
```sh
sudo apt update
sudo apt install build-essential libssl-dev pkg-config

cargo install cargo-generate
cargo generate --git https://github.com/esp-rs/esp-idf-template cargo

cargo install ldproxy # ldproxy (链接器代理，ESP-IDF 编译必备)

cargo install espup # 安装 ESP32 的工具链，如 Clang 和 GCC
espup install
# 安装完成后，记得按照屏幕提示 source 一下环境变量文件，通常是：
. $HOME/export-esp.sh
```

## 修改 WIFI 配置

```rs
const WIFI_SSID: &str = "你的WIFI名称";
const WIFI_PASS: &str = "你的WIFI密码";
```

## 编译&&烧录
```sh
cargo b --release

# 在可以连接到串口(COM)的位置,安装espflash
cargo install espflash
espflash flash --monitor target/xtensa-esp32-espidf/debug/esp-idf

```
