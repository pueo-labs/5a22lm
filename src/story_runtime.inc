; Story runtime ABI 1. Caller selects an aligned direct page in low WRAM
; and enters each operation in native A16/X16. Public fields are words.
RT_STATE = $00
RT_EPOCH = $02
RT_CANCEL_REQ = $04
RT_FRAGMENT_LEN = $06
RT_LAST_ERROR = $08
RT_PROMPT_ADDR = $0a
RT_PROMPT_BANK = $0c
RT_PROMPT_LEN = $0e
RT_OUTPUT_LIMIT = $10
RT_ACTIVE_ADDR = $12
RT_ACTIVE_BANK = $14
RT_ACTIVE_LEN = $16
RT_ACTIVE_LIMIT = $18
RT_GENERATED = $1a

RT_READY = 1
RT_BUSY = 2
RT_FRAGMENT = 3
RT_DONE = 4
RT_CANCELLED = 5
RT_ERROR = 7

; A is the consumer's backend self-check result, one if available.
.proc rt_init
    .a16
    .i16
    cmp #1
    beq :+
    lda #RT_ERROR
:
    sta z:RT_STATE
    stz z:RT_EPOCH
    stz z:RT_CANCEL_REQ
    stz z:RT_FRAGMENT_LEN
    stz z:RT_LAST_ERROR
    stz z:RT_GENERATED
    rts
.endproc

.proc rt_begin_job
    .a16
    lda z:RT_STATE
    beq @not_ready
    cmp #RT_ERROR
    beq @not_ready
    cmp #RT_BUSY
    beq @busy
    cmp #RT_FRAGMENT
    beq @busy
    lda z:RT_FRAGMENT_LEN
    bne @busy
    lda z:RT_OUTPUT_LIMIT
    beq @bad
    lda z:RT_PROMPT_LEN
    beq @bad
    clc
    adc z:RT_OUTPUT_LIMIT
    bcs @full
    cmp #257
    bcs @full
    lda z:RT_PROMPT_BANK
    cmp #256
    bcs @bad
    sta z:RT_ACTIVE_BANK
    lda z:RT_PROMPT_ADDR
    sta z:RT_ACTIVE_ADDR
    lda z:RT_PROMPT_LEN
    sta z:RT_ACTIVE_LEN
    lda z:RT_OUTPUT_LIMIT
    sta z:RT_ACTIVE_LIMIT
    stz z:RT_GENERATED
    stz z:RT_LAST_ERROR
    stz z:RT_CANCEL_REQ
    lda #RT_BUSY
    sta z:RT_STATE
    lda z:RT_EPOCH
    inc a
    and #255
    bne :+
    inc a
:
    sta z:RT_EPOCH
    clc
    rts
@not_ready:
    lda #1
    bra @refuse
@busy:
    lda #2
    bra @refuse
@bad:
    lda #3
    bra @refuse
@full:
    lda #4
@refuse:
    sta z:RT_LAST_ERROR
    sec
    rts
.endproc

.proc rt_cancel
    .a16
    lda z:RT_STATE
    cmp #RT_BUSY
    beq :+
    cmp #RT_FRAGMENT
    beq :+
    cmp #RT_DONE
    bne @end
:
    lda #1
    sta z:RT_CANCEL_REQ
    stz z:RT_FRAGMENT_LEN
    lda #RT_CANCELLED
    sta z:RT_STATE
@end:
    rts
.endproc

.proc rt_get_fragment
    .a16
    cmp z:RT_EPOCH
    bne @empty
    lda z:RT_CANCEL_REQ
    bne @empty
    lda z:RT_STATE
    cmp #RT_DONE
    beq @read
    cmp #RT_FRAGMENT
    bne @empty
@read:
    lda z:RT_FRAGMENT_LEN
    stz z:RT_FRAGMENT_LEN
    rts
@empty:
    lda #0
    rts
.endproc

; Backend hook rt_advance writes the consumer's bounded fragment buffer and
; returns A = byte count (0..RT_FRAGMENT_CAP) and carry set on final token.
; The caller checks RT_CANCEL_REQ between layers as well as on return.
.proc rt_step
    .a16
    lda z:RT_CANCEL_REQ
    bne @cancel
    lda z:RT_STATE
    cmp #RT_FRAGMENT
    bne @check
    lda z:RT_FRAGMENT_LEN
    bne @state
    lda #RT_BUSY
    sta z:RT_STATE
@check:
    cmp #RT_BUSY
    bne @state
    jsr rt_advance
    ; A cancellation raised during the backend invalidates the entire step,
    ; including its byte count and final flag. LDA/PLA preserve carry.
    pha
    lda z:RT_CANCEL_REQ
    beq :+
    pla
    jmp rt_cancel
:
    pla
    bcs @last
    cmp #(RT_FRAGMENT_CAP+1)
    bcs @error
    sta z:RT_FRAGMENT_LEN
    inc z:RT_GENERATED
    lda z:RT_GENERATED
    cmp z:RT_ACTIVE_LIMIT
    bcs @done
    lda z:RT_FRAGMENT_LEN
    beq @state
    lda #RT_FRAGMENT
    bra @set
@last:
    cmp #(RT_FRAGMENT_CAP+1)
    bcs @error
    sta z:RT_FRAGMENT_LEN
    inc z:RT_GENERATED
@done:
    lda #RT_DONE
@set:
    sta z:RT_STATE
@state:
    lda z:RT_CANCEL_REQ
    bne @cancel
    lda z:RT_STATE
    rts
@error:
    stz z:RT_FRAGMENT_LEN
    lda #RT_ERROR
    sta z:RT_STATE
    rts
@cancel:
    jmp rt_cancel
.endproc

; A caller in a different program bank may opt into these five long entries.
; The backend and controller still share one bank. JSR/RTL preserves the
; ordinary return registers and flags, including the admission carry.
.ifdef RT_LONG_CALLS
.macro rt_long_entry entry, routine
entry:
    jsr routine
    rtl
.endmacro
rt_long_entry rt_init_long, rt_init
rt_long_entry rt_begin_job_long, rt_begin_job
rt_long_entry rt_step_long, rt_step
rt_long_entry rt_get_fragment_long, rt_get_fragment
rt_long_entry rt_cancel_long, rt_cancel
.endif
