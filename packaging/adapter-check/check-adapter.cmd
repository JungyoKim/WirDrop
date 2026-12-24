@echo off
rem Reads a TP-Link Archer T3U Plus (USB 2357:0138) to see whether WirDrop's driver fits it.
rem
rem   1. puts that adapter on WinUSB, a driver that comes with Windows
rem   2. reads its chip, board type and factory TX power (adapter-check.txt)
rem   3. gives it back to its Wi-Fi driver
rem
rem Only 2357:0138 is touched. No firmware is loaded, the radio stays off, nothing is installed and
rem nothing is sent anywhere. The result has no MAC address or serial number in it.
setlocal
cd /d "%~dp0"
set "ID=2357:0138"
set "OUT=%~dp0adapter-check.txt"

net session >nul 2>&1
if not errorlevel 1 goto admin
echo Windows will ask for administrator rights: changing an adapter's driver needs them.
set "SELF=%~f0"
powershell -NoProfile -Command "Start-Process -FilePath $env:SELF -Verb RunAs"
if errorlevel 1 pause
exit /b

:admin
echo [1/3] Putting the adapter on WinUSB...
start "" /wait "%~dp0WirDrop.exe" --setup --driver on --adapter %ID%
if errorlevel 1 echo       That failed. The log is "%LOCALAPPDATA%\WirDrop\logs\setup.log"

echo [2/3] Reading it...
set USBFWD_VID=0x2357
set USBFWD_PID=0x0138
"%~dp0usbfwd.exe" --identify > "%OUT%" 2>&1

echo [3/3] Giving it back to its Wi-Fi driver...
start "" /wait "%~dp0WirDrop.exe" --setup --driver off --adapter %ID%
if errorlevel 1 echo       That failed. The log is "%LOCALAPPDATA%\WirDrop\logs\setup.log"

echo.
type "%OUT%"
echo.
echo Done. The text above is also in adapter-check.txt.
echo If the adapter's Wi-Fi doesn't come back within a minute, unplug it and plug it in again.
pause
