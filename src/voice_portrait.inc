; BG1 in Mode 1. All portrait patterns stay resident. The only display
; writes during playback replace two adjacent BG1 cells in VBlank.
.proc portrait_init
    .a8
    .i16
    stz HDMAEN
    lda #1
    sta BGMODE
    sta TM
    stz BG12NBA
    lda #$20
    sta BG1SC
    stz MOSAIC
    stz TS
    stz SETINI
    stz TMW
    stz CGWSEL
    stz CGADSUB
    stz BG1HOFS
    stz BG1HOFS
    lda #$ff
    sta BG1VOFS
    stz BG1VOFS
    stz CGADD
    ldx #0
@color:
    lda portrait_colors,x
    sta CGDATA
    inx
    cpx #portrait_colors_end-portrait_colors
    bne @color
    lda #$80
    sta VMAIN
    ldx #0
    stx VMADD
@tiles:
    lda portrait_tiles,x
    sta VMDATAL
    inx
    lda portrait_tiles,x
    sta a:$2119
    inx
    cpx #PORTRAIT_BYTES
    bne @tiles
    ldx #$2000
    stx VMADD
    ldx #0
@map:
    lda portrait_map,x
    sta VMDATAL
    inx
    lda portrait_map,x
    sta a:$2119
    inx
    cpx #2048
    bne @map
    lda #$ff
    sta a:$18
    lda #15
    sta INIDISP
    rts
.endproc

.proc portrait_poll
    .a8
    .i16
    ; Port 2 is written by the SPC700 after DSP KON/KOFF, independently
    ; of the S-CPU's outbound request or estimated syllable duration.
    lda a:$2142
    cmp a:$18
    beq @done
    sta a:$18
    cmp #3
    bcc @mouth
    lda #3
@mouth:
    rep #$20
    .a16
    and #$00ff
    asl
    asl
    tax
    lda #$2000+14*32+15
    sta VMADD
    lda portrait_poses,x
    sta VMDATAL
    lda portrait_poses+2,x
    sta VMDATAL
    sep #$20
    .a8
@done:
    rts
.endproc
.byte "VOICE-ART",0
portrait_tiles: .res PORTRAIT_BYTES
portrait_map: .res 2048
portrait_poses: .res 16
portrait_colors: .res 24
portrait_colors_end:
