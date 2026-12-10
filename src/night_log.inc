; Battery-backed watch log. Each 16-byte slot is self-contained. Publish the
; magic last so a reset during any earlier byte write preserves the old slot.
LOG_SLOT = $1560
LOG_SEQ = $1562
LOG_COUNT = $1564
LOG_ENTRIES = $1566
LOG_BASE = $700000
LOG_MAGIC = $4c4e

.proc read_slot
    .a16
    .i16
    lda f:LOG_BASE,x
    cmp #LOG_MAGIC
    bne @bad
    lda f:LOG_BASE+2,x
    eor f:LOG_BASE+8,x
    cmp #$ffff
    bne @bad
    lda f:LOG_BASE+4,x
    beq @bad
    cmp #5
    bcs @bad
    eor f:LOG_BASE+10,x
    cmp #$ffff
    bne @bad
    lda f:LOG_BASE+6,x
    cmp #256
    bcs @bad
    eor f:LOG_BASE+12,x
    cmp #$ffff
    bne @bad
    sec
    rts
@bad:
    clc
    rts
.endproc

.proc load_log
    .a16
    .i16
    stz a:LOG_COUNT
    stz a:LOG_ENTRIES
    stz a:LOG_SEQ
    ldx #16
    stx a:LOG_SLOT
    ldx #0
    jsr read_slot
    bcc @second
    stx a:LOG_SLOT
    lda f:LOG_BASE+2,x
    sta a:LOG_SEQ
@second:
    ldx #16
    jsr read_slot
    bcc @first
    cpx a:LOG_SLOT
    beq @take
    lda a:LOG_SEQ
    inc a
    cmp f:LOG_BASE+2,x
    beq @take
@first:
    ldx a:LOG_SLOT
    cpx #16
    beq @done
@take:
    stx a:LOG_SLOT
    lda f:LOG_BASE+2,x
    sta a:LOG_SEQ
    lda f:LOG_BASE+4,x
    sta a:LOG_COUNT
    lda f:LOG_BASE+6,x
    sta a:LOG_ENTRIES
@done:
    rts
.endproc

; The QA build can stop between the two little-endian bus writes of a
; native word store. The ordinary cartridge assembles one STA long,X.
.macro store_log_word offset
.ifdef CUT_LOG
    php
    sep #$20
    .a8
    sta f:LOG_BASE+offset,x
    jsr cut_after_byte
    xba
    sta f:LOG_BASE+offset+1,x
    jsr cut_after_byte
    xba
    plp
    .a16
.else
    sta f:LOG_BASE+offset,x
.endif
.endmacro

.ifdef CUT_LOG
LOG_WRITES = $1568
LOG_HALTED = $156a
.proc cut_after_byte
    .a8
    pha
    inc a:LOG_WRITES
    lda a:LOG_WRITES
    cmp cut_index
    bne @resume
    sta a:LOG_HALTED
@stopped:
    bra @stopped
@resume:
    pla
    rts
.endproc
.byte "MIDNIGHT-CUT-BYTE",0
cut_index: .byte 0
.endif
.proc file_night
    .a16
    .i16
.ifdef CUT_LOG
    stz a:LOG_WRITES
    stz a:LOG_HALTED
.endif
    jsr load_log
    lda a:LOG_SLOT
    eor #16
    tax
    lda #0
    store_log_word 0
    lda a:LOG_SEQ
    inc a
    store_log_word 2
    eor #$ffff
    store_log_word 8
    lda a:LOG_COUNT
    cmp #4
    bcs :+
    inc a
:
    store_log_word 4
    eor #$ffff
    store_log_word 10
    lda a:LOG_ENTRIES
    asl a
    asl a
    ora a:CLUE
    and #255
    ldy a:PICK
    beq :+
    ora #2
:
    store_log_word 6
    eor #$ffff
    store_log_word 12
    lda #LOG_MAGIC
    store_log_word 0
    rts
.endproc

.proc draw_log
    .a16
    .i16
    jsr load_log
    ldx #18*64+4
    lda a:LOG_COUNT
    bne @row
    ldy #empty_text
    bra @word
@row:
    lda a:LOG_ENTRIES
    and #3
    asl a
    tay
    lda log_lines,y
    tay
@word:
    lda $0000,y
    and #255
    beq @next
    cmp #32
    bne :+
    lda #64
:
    sec
    sbc #64
    ora #$2000
    sta a:SHADOW,x
    iny
    inx
    inx
    bra @word
@next:
    lda a:LOG_COUNT
    beq @done
    dec a:LOG_COUNT
    beq @done
    lsr a:LOG_ENTRIES
    lsr a:LOG_ENTRIES
    txa
    and #$ffc0
    clc
    adc #132
    tax
    bra @row
@done:
    rts
log_lines: .word stamp_fix,pulse_fix,stamp_raw,pulse_raw
stamp_fix: caption "VOICE STAMP   CORRECTED"
pulse_fix: caption "THREE PULSES  CORRECTED"
stamp_raw: caption "VOICE STAMP   KEPT RAW"
pulse_raw: caption "THREE PULSES  KEPT RAW"
empty_text: caption "NO NIGHTS FILED"
.endproc
