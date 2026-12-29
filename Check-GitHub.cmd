@echo off
setlocal
cd /d "%~dp0" || exit /b 1
echo Checking SmoothLite locally. No files will be pushed or released.
python tools\smoothlite.py doctor
if errorlevel 1 goto failed
python tools\smoothlite.py check
if errorlevel 1 goto failed
echo GitHub checks passed.
pause
exit /b 0
:failed
echo Check failed. Share just the error message, never a token.
pause
exit /b 1
