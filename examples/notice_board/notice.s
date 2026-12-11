; Super Village Notice Board. Standalone consumer of the relocatable story ABI.
.p816
.smart
.include "hw.inc"
.include "ppu_init.inc"
.segment "CODE"
.ifdef NOTICE_GAME
    jmp reset
    jmp rumor_done
    jmp rumor_cancel
    jmp live_choose
.endif
RT_FRAGMENT_CAP = 28
.include "story_runtime.inc"
DISPLAY = $0800
TEXT = $1100
BOARD = $40
SEEN = $42
CHOICE = $44
PREVIOUS = $46
FILED = $48
MAP_READY = $4a
UPLOAD_BYTES = $4c
UPLOAD_PEAK = $4e
; Old HUD rows 19 through 23, indexed by their original tilemap offset.
OLD_ROWS = $1600
FIRST_BYTE = $50
END_BYTE = $52
ROW_BASE = $54
SPAN_COUNT = $56
QUEUE = $1360

; The archive backend accepts only the three ROM evidence identifiers. The
; game owns the clue bits and the return. A rejected ID cannot grant either.
.proc rt_advance
    .a16
    .i16
.ifdef NOTICE_GAME
    lda z:RT_ACTIVE_LEN
    cmp #1
    beq :+
    jmp rumor_forward
:
.endif
    ldy #0
    lda [RT_ACTIVE_ADDR],y
    and #255
    cmp #3
    bcs @unknown
    asl a
    tax
    lda responses,x
    tay
    bra @copy
@unknown:
    ldy #unknown
@copy:
    ldx #0
@letter:
    lda a:0,y
    and #255
    beq @done
    sta a:TEXT,x
    iny
    inx
    cpx #RT_FRAGMENT_CAP
    bcc @letter
@done:
    txa
    sec
    rts
responses: .word copper, lamp, owner
copper: .asciiz "MIRA LOST A COPPER KETTLE"
lamp: .asciiz "A COPPER HANDLE BY THE LAMP"
owner: .asciiz "MIRA WAITS BY THE DOOR"
unknown: .asciiz "NO SUCH POSTING"
.endproc

; DMA channel zero transfers BG1 words at VBlank, with D pointing at the
; consumer's page throughout. Use absolute registers even with D relocated.
.macro transfer source, bank, target, length
    .a8
    lda #bank
    sta a:$4304
    rep #$20
    .a16
    lda #source
    sta a:$4302
    lda #target
    sta a:$2116
    lda #length
    sta a:$4305
    sep #$20
    .a8
    lda #1
    sta a:$420b
.endmacro

.proc reset
    sei
    clc
    xce
    cld
    rep #$30
    .a16
    .i16
    ldx #$01ff
    txs
    phk
    plb
    lda #$1200
    tcd
    lda #1
    jsr rt_init
.ifdef NOTICE_GAME
    stz z:OWNER_READ
    jsr rumor_clear
.endif
.ifdef NOTICE_PIN
    jsr pin_cancel
    sta f:PIN_KEPT
.endif
    stz z:BOARD
    stz z:SEEN
    stz z:CHOICE
    stz z:FILED
    stz z:MAP_READY
    stz z:UPLOAD_PEAK
    ; A button held through power-on is not a press until it is released.
    lda #$ffff
    sta z:PREVIOUS
    sep #$20
    .a8
    lda #$8f
    sta a:$2100
    ppu_quiet
    stz a:$4200
    lda #$80
    sta a:$4201
    stz a:$420c
    stz a:$212d
    lda #1
    sta a:$2105
    sta a:$210b
    sta a:$212c
    stz a:$2107
    stz a:$210d
    stz a:$210d
    lda #$ff
    sta a:$210e
    stz a:$210e
    lda #$80
    sta a:$2115
    stz a:$2121
    ldx #0
@palette:
    lda colors,x
    sta a:$2122
    inx
    cpx #32
    bne @palette
.ifdef PICTURE_BANKS
    ldx #0
@extra_colors:
    lda extra_colors,x
    sta a:$2122
    inx
    cpx #224
    bne @extra_colors
.endif
    lda #1
    sta a:$4300
    lda #$18
    sta a:$4301
.ifdef NOTICE_GAME
    transfer tiles,$8f,$1000,8192
.else
    transfer tiles,0,$1000,8192
.endif
    rep #$20
    .a16
    ldx #0
@map:
    lda room_map,x
    sta a:DISPLAY,x
    inx
    inx
    cpx #1024
    bne @map
    jsr paint
    .a8
    lda #$0f
    sta a:$2100
    lda #1
    sta a:$4200
@active:
    lda a:$4212
    bmi @active
@vblank:
    lda a:$4212
    bpl @vblank
@start:
    lda a:$4212
    bpl @active
    and #1
    beq @start
@finish:
    lda a:$4212
    and #1
    bne @finish
    rep #$20
    .a16
    lda z:PREVIOUS
    eor #$ffff
    and a:$4218
    tax
    lda a:$4218
    sta z:PREVIOUS
    txa
    bit #$8000
    bne @back
    bit #$0300
    bne @select
.ifdef NOTICE_GAME
    bit #$0040
    beq :+
.ifdef NOTICE_PIN
    jsr pin_cancel
.endif
    jsr rumor_request
    jmp @paint
:
.endif
    bit #$1080
    bne @read
.ifdef NOTICE_PIN
    bit #$4000
    beq :+
    jsr pin_press
    jmp @paint
:
.endif
    jmp @idle
@back:
.ifdef NOTICE_PIN
    jsr pin_cancel
.endif
.ifdef NOTICE_GAME
    jsr rumor_clear
.endif
    jsr rt_cancel
    stz z:CHOICE
    jmp @paint
@select:
    bit #$0100
    beq @left
    lda z:BOARD
    inc a
    cmp #3
    bcc @set
    lda #0
    bra @set
@left:
    lda z:BOARD
    bne :+
    lda #3
:
    dec a
@set:
    sta z:BOARD
.ifdef NOTICE_PIN
    jsr pin_cancel
.endif
.ifdef NOTICE_GAME
    jsr rumor_clear
.endif
    stz z:CHOICE
    jsr rt_cancel
    bra @paint
@read:
.ifdef NOTICE_PIN
    jsr pin_cancel
.endif
.ifdef NOTICE_GAME
    jsr rumor_clear
.endif
    lda z:BOARD
    tax
.ifdef BANKED_POST
    ; Use distinct bytes at the same 16-bit address in each WRAM bank.
    lda sources,x
    and #255
    sta f:$7f1780
    lda #255
    sta a:$1780
    lda #$1780
    sta z:RT_PROMPT_ADDR
    lda #$7f
    sta z:RT_PROMPT_BANK
.else
    clc
    adc #sources
    sta z:RT_PROMPT_ADDR
.ifdef NOTICE_GAME
    lda #$8f
    sta z:RT_PROMPT_BANK
.else
    stz z:RT_PROMPT_BANK
.endif
.endif
    lda #1
    sta z:RT_PROMPT_LEN
    sta z:RT_OUTPUT_LIMIT
    jsr rt_begin_job
    bcs @idle
    jsr rt_step
    lda z:RT_EPOCH
    jsr rt_get_fragment
    sta z:CHOICE
    beq @paint
    ldx z:BOARD
    lda sources,x
    and #255
    cmp #3
    bcs @paint
    cmp #2
    beq @return
    tax
    lda bits,x
    and #255
    ora z:SEEN
    sta z:SEEN
    bra @paint
@return:
.ifdef NOTICE_GAME
    lda #1
    sta z:OWNER_READ
.endif
    lda z:SEEN
    cmp #3
    bne @paint
    lda #1
    sta z:FILED
@paint:
    jsr paint
    jmp @active
@idle:
    sep #$20
    .a8
    jmp @active
.endproc

; Read both halves while the same latched pair is held. The top seven
; bits on the second read are open bus and are discarded.
.macro sample_hv destination
    .a8
    lda a:SLHV
    lda a:OPHCT
    sta a:destination
    lda a:OPHCT
    and #1
    sta a:destination+1
    lda a:OPVCT
    sta a:destination+2
    lda a:OPVCT
    and #1
    sta a:destination+3
.endmacro
.proc paint
    .a16
    .i16
    lda z:MAP_READY
    beq @cold
    ; Snapshot the HUD, including the optional pin on row 22.
    ldx #19*64
@old:
    lda a:DISPLAY,x
    sta a:OLD_ROWS-19*64,x
    inx
    inx
    cpx #24*64
    bne @old
@cold:
    ldx #1024
    lda #0
@clear:
    sta a:DISPLAY,x
    inx
    inx
    cpx #2048
    bne @clear
    ldy #title
    ldx #16*64+4
    jsr write_line
    lda z:BOARD
    asl a
    tax
    lda boards,x
    tay
    ldx #19*64+4
    jsr write_line
.ifdef NOTICE_GAME
    lda f:LIVE_FINISHED
    beq :+
    jsr rumor_caption
    bra @file
:
.endif
    lda z:CHOICE
    beq @prompt
    tax
    sep #$20
    .a8
    stz a:TEXT,x
    rep #$20
    .a16
    ldy #TEXT
    bra @detail
@prompt:
    ldy #inspect
@detail:
    ldx #21*64+4
    jsr write_line
@file:
.ifdef NOTICE_PIN
    jsr pin_render
.endif
    lda z:FILED
    beq @controls
    ldy #returned
    ldx #23*64+4
    jsr write_line
@controls:
.ifdef NOTICE_PIN
    ldy #pin_hint
    ldx #24*64+4
    jsr write_line
.endif
    ldy #pad_text
    ldx #26*64+4
    jsr write_line
    stz z:SPAN_COUNT
    stz z:UPLOAD_BYTES
    lda z:MAP_READY
    beq @wait
    lda #19*64
    jsr stage_row
    lda #21*64
    jsr stage_row
.ifdef NOTICE_PIN
    lda #22*64
    jsr stage_row
.endif
    lda #23*64
    jsr stage_row
    lda z:UPLOAD_BYTES
    cmp z:UPLOAD_PEAK
    bcc @wait
    sta z:UPLOAD_PEAK
@wait:
    sep #$20
    .a8
@out:
    lda a:$4212
    bmi @out
@in:
    lda a:$4212
    bpl @in
    lda z:MAP_READY
    bne @spans
    transfer DISPLAY,$7e,0,2048
    lda #1
    sta z:MAP_READY
    rts
@spans:
    sample_hv $1378
    lda #$7e
    sta a:$4304
    ldx #0
@next:
    rep #$20
    .a16
    txa
    cmp z:SPAN_COUNT
    beq @done
    lda a:QUEUE,x
    sta a:$4302
    lda a:QUEUE+2,x
    sta a:$2116
    lda a:QUEUE+4,x
    sta a:$4305
    sep #$20
    .a8
    lda #1
    sta a:$420b
    rep #$20
    .a16
    txa
    clc
    adc #6
    tax
    bra @next
@done:
    sep #$20
    .a8
    sample_hv $137c
    rts
.endproc
; Stage one contiguous span from the first to the last modified word.
; Rows stay independent, so updates never bridge a title or artwork row.
.proc stage_row
    .a16
    .i16
    sta z:ROW_BASE
    clc
    adc #64
    sta z:END_BYTE
    lda z:ROW_BASE
    tax
@first:
    lda a:DISPLAY,x
    cmp a:OLD_ROWS-19*64,x
    bne @found
    inx
    inx
    txa
    cmp z:END_BYTE
    bne @first
    rts
@found:
    stx z:FIRST_BYTE
    ldx z:END_BYTE
@last:
    dex
    dex
    lda a:DISPLAY,x
    cmp a:OLD_ROWS-19*64,x
    beq @last
    txa
    sec
    sbc z:FIRST_BYTE
    inc a
    inc a
    ldx z:SPAN_COUNT
    sta a:QUEUE+4,x
    clc
    adc z:UPLOAD_BYTES
    sta z:UPLOAD_BYTES
    lda z:FIRST_BYTE
    lsr a
    sta a:QUEUE+2,x
    lda z:FIRST_BYTE
    clc
    adc #DISPLAY
    sta a:QUEUE,x
    txa
    clc
    adc #6
    sta z:SPAN_COUNT
    rts
.endproc
.proc write_line
    .a16
@char:
    lda a:0,y
    and #255
    beq @done
    cmp #46
    bne :+
    lda #27
    bra @tile
:
    cmp #32
    bne :+
    lda #64
:
    sec
    sbc #64
@tile:
    sta a:DISPLAY,x
    inx
    inx
    iny
    bra @char
@done:
    rts
.endproc
title: .asciiz "VILLAGE NOTICE BOARD"
boards: .word missing, lantern, door
missing: .asciiz "POSTING   LOST KETTLE"
lantern: .asciiz "POSTING   EVENING LAMP"
door: .asciiz "POSTING   RETURN TO MIRA"
inspect: .asciiz "A  READ THE POSTING"
returned: .asciiz "THE KETTLE IS HOME"
.ifdef NOTICE_GAME
pad_text: .asciiz "LEFT RIGHT  X RUMOR  B FOLD"
.include "rumor.inc"
.else
pad_text: .asciiz "LEFT RIGHT  PICK   B  FOLD"
.endif
.ifdef NOTICE_PIN
.include "pin.inc"
.endif
bits: .byte 1,2
sources:
.ifdef BAD_POST
.byte 0,9,2
.else
.byte 0,1,2
.endif
rti_stub: rti
.byte "TOKENS4SNES-NOTICES",0
colors: .res 32
room_map: .res 1024
tiles: .res 8192
.ifdef PICTURE_BANKS
extra_colors: .res 224
.endif
.segment "HEADER"
.byte "VILLAGE NOTICE BOARD "
.byte $20,0,5,0,1,0,0
.word 0,0
.segment "VECTORS"
.word 0,0,rti_stub,rti_stub,rti_stub,rti_stub,0,rti_stub
.word 0,0,rti_stub,0,rti_stub,rti_stub,reset,rti_stub
