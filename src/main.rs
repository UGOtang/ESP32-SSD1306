use anyhow::Result;
use embedded_graphics::{
    mono_font::{ascii::FONT_6X10, MonoTextStyleBuilder},
    pixelcolor::BinaryColor,
    prelude::*,
    text::{Baseline, Text},
};
use embedded_svc::{
    http::Method,
    io::Write,
    wifi::{AuthMethod, ClientConfiguration, Configuration},
};
use esp_idf_hal::{
    i2c::{I2cConfig, I2cDriver},
    peripherals::Peripherals,
    prelude::*,
};
use esp_idf_svc::{
    eventloop::EspSystemEventLoop,
    http::server::EspHttpServer,
    nvs::EspDefaultNvsPartition,
    wifi::{BlockingWifi, EspWifi},
};

// 【修复 1】 从正确的 crate 导入 I2CInterface 结构体类型
use display_interface_i2c::I2CInterface;
// 导入 SSD1306 相关
use ssd1306::{mode::BufferedGraphicsMode, prelude::*, I2CDisplayInterface, Ssd1306};

use std::sync::mpsc;

// =================配置区域=================
const WIFI_SSID: &str = "你的WIFI名称";
const WIFI_PASS: &str = "你的WIFI密码";
// =========================================

// 定义类型别名，方便后面函数签名使用
type MyDisplay<'a> = Ssd1306<
    I2CInterface<I2cDriver<'a>>,
    DisplaySize128x64,
    BufferedGraphicsMode<DisplaySize128x64>,
>;

fn main() -> Result<()> {
    esp_idf_svc::sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();

    let peripherals = Peripherals::take()?;
    let sys_loop = EspSystemEventLoop::take()?;
    let nvs = EspDefaultNvsPartition::take()?;

    // --- I2C & Display Setup ---
    let i2c = peripherals.i2c0;
    let sda = peripherals.pins.gpio21;
    let scl = peripherals.pins.gpio22;

    let config = I2cConfig::new().baudrate(400.kHz().into());
    let i2c_driver = I2cDriver::new(i2c, sda, scl, &config)?;

    // 使用 display_interface_i2c 提供的接口包装驱动
    let interface = I2CDisplayInterface::new(i2c_driver);
    
    let mut display = Ssd1306::new(interface, DisplaySize128x64, DisplayRotation::Rotate0)
        .into_buffered_graphics_mode();

    display.init().unwrap();
    display.clear(BinaryColor::Off).unwrap();

    draw_screen(&mut display, "Init...", "Connecting...", 0)?;

    // --- Wifi Setup ---
    let mut wifi = BlockingWifi::wrap(
        EspWifi::new(peripherals.modem, sys_loop.clone(), Some(nvs))?,
        sys_loop,
    )?;

    connect_wifi(&mut wifi)?;

    let ip_info = wifi.wifi().sta_netif().get_ip_info()?;
    let ip_addr = ip_info.ip.to_string();
    log::info!("Wi-Fi Connected! IP: {}", ip_addr);

    draw_screen(&mut display, &format!("IP: {}", ip_addr), "Waiting...", 0)?;

    // --- Channel & HTTP Server ---
    let (tx, rx) = mpsc::channel::<()>();
    
    let mut server = EspHttpServer::new(&esp_idf_svc::http::server::Configuration::default())?;

    // 【修复 2】 显式指定闭包返回类型 `-> anyhow::Result<()>`
    // 这样编译器就知道怎么统一处理错误了
    server.fn_handler("/", Method::Get, move |req| -> anyhow::Result<()> {
        // 发送信号 (忽略错误，防止 panic)
        if let Err(e) = tx.send(()) {
            log::error!("Signal error: {}", e);
        }

        let html = "<html><body><h1>ESP32 Counter</h1><p>Check OLED.</p></body></html>";
        req.into_ok_response()?.write_all(html.as_bytes())?;
        
        Ok(())
    })?;

    log::info!("HTTP Server running...");

    // --- Main Loop ---
    let mut visit_count = 0;
    
    // 初始画面
    draw_screen(&mut display, &format!("IP: {}", ip_addr), "Visits: 0", 0)?;

    loop {
        match rx.recv() {
            Ok(_) => {
                visit_count += 1;
                log::info!("Visit: {}", visit_count);
                // 收到请求后刷新屏幕
                draw_screen(
                    &mut display,
                    &format!("IP: {}", ip_addr),
                    &format!("Visits: {}", visit_count),
                    visit_count,
                )?;
            }
            Err(e) => {
                log::error!("Channel closed: {}", e);
                break;
            }
        }
    }

    Ok(())
}

fn connect_wifi(wifi: &mut BlockingWifi<EspWifi<'static>>) -> Result<()> {
    let wifi_configuration: Configuration = Configuration::Client(ClientConfiguration {
        ssid: WIFI_SSID.try_into().unwrap(),
        bssid: None,
        auth_method: AuthMethod::WPA2Personal,
        password: WIFI_PASS.try_into().unwrap(),
        channel: None,
        ..Default::default()
    });

    wifi.set_configuration(&wifi_configuration)?;
    wifi.start()?;
    wifi.connect()?;
    wifi.wait_netif_up()?;
    Ok(())
}

fn draw_screen(
    display: &mut MyDisplay<'_>,
    line1: &str,
    line2: &str,
    count: u32,
) -> Result<()> {
    // 所有的 Result 错误都统一转换为 anyhow::Error
    display.clear(BinaryColor::Off).map_err(|e| anyhow::anyhow!("Display clear error: {:?}", e))?;

    let text_style = MonoTextStyleBuilder::new()
        .font(&FONT_6X10)
        .text_color(BinaryColor::On)
        .build();

    Text::with_baseline(line1, Point::new(0, 0), text_style, Baseline::Top)
        .draw(display)
        .map_err(|e| anyhow::anyhow!("Draw text error: {:?}", e))?;

    Text::with_baseline(line2, Point::new(0, 20), text_style, Baseline::Top)
        .draw(display)
        .map_err(|e| anyhow::anyhow!("Draw text error: {:?}", e))?;

    // 简单的进度条
    let width = (count % 128) as i32;
    embedded_graphics::primitives::Line::new(Point::new(0, 50), Point::new(width, 50))
        .into_styled(embedded_graphics::primitives::PrimitiveStyle::with_stroke(
            BinaryColor::On,
            2,
        ))
        .draw(display)
        .map_err(|e| anyhow::anyhow!("Draw line error: {:?}", e))?;

    // 这里的 flush 是 Ssd1306 自己的方法，不是 trait 方法
    display.flush().map_err(|e| anyhow::anyhow!("Display flush error: {:?}", e))?;

    Ok(())
}