@echo off
cd /d "%~dp0"
cargo build --release || (echo. & echo Build failed. Copy the messages above. & pause & exit /b 1)
copy /y target\release\adder-control.exe . >nul || (echo. & echo Could not replace adder-control.exe. Quit it from the tray, then run this again. & pause & exit /b 1)
echo.
echo Done. adder-control.exe is now in this folder.
pause
