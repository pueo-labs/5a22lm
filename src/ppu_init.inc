; Shared S-PPU power-on hygiene. Include after hw.inc.
;
; A console powers on with the window, color-math, mosaic and SETINI
; registers holding whatever the PPU latched. Emulators zero them, so a
; program that never writes them looks right in an emulator and can show
; stray windows, tinted color math, mosaic blocks or interlace on hardware.
; Every reset expands ppu_quiet before it turns the display on. rom-check
; walks the reset path and rejects an image that turns the display on first.
;
; ppu_quiet writes each register to its inert value. Expand it after the
; reset has forced blank and before it sets any of these registers itself.
; COLDATA needs $E0 to zero all three fixed-color channels; a plain STZ
; selects no channel and changes nothing. The data bank must be a system
; bank ($00-$3F or $80-$BF). A, X, Y, P, D and DB are preserved.
.macro ppu_quiet
    php
    sep #$20
    pha
    stz MOSAIC
    stz W12SEL
    stz W34SEL
    stz WOBJSEL
    stz WH0
    stz WH1
    stz WH2
    stz WH3
    stz WBGLOG
    stz WOBJLOG
    stz TMW
    stz TSW
    stz CGWSEL
    stz CGADSUB
    lda #$e0
    sta COLDATA
    stz SETINI
    pla
    plp
.endmacro

; Wait for the start of the next VBlank, so a forced blank that follows
; begins on a frame boundary instead of tearing the visible frame. A is
; 8-bit and the data bank is a system bank. Clobbers A.
.macro vblank_edge
    .local visible, blank
visible:
    lda a:$4212
    bmi visible
blank:
    lda a:$4212
    bpl blank
.endmacro

; Turn the display on at `level` inside a VBlank. Work that finished
; within the current VBlank shows at once; otherwise the screen stays
; blank to the next VBlank, so no frame is drawn half blank. A is 8-bit.
.macro show_in_vblank level
    .local wait, on
    lda a:$4212
    bmi on
wait:
    lda a:$4212
    bpl wait
on:
    lda #level
    sta INIDISP
.endmacro
