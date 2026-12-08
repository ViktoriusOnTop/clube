# Clube
<sup>(clube is a typo i meant to type club but pressed e btw)</sup>

### what is
Clube is a backend for [clubcreate!](kanjclubs.vercel.app) (please note that this opens my friend [who made the [frontend](https://github.com/VK-WINNER/ClubCreateTest)]'s supabase test, not the backend [i dont have the money for a server lol]). the [frontend](https://github.com/VK-WINNER/ClubCreateTest)'s main branch has the backend wired up. he has the test on vaishnavbrnch if you wanna see :D.

Clubcreate is a app to apply to make clubs and it has a chat and stuff :D. It has vulnerabilities which i will fix in later releases but school stuff :(

It uses socketioxide for the chat, axum for the server, OPAQUE auth (better login/signup since pass is never stored, not even in RAM :0), and heed for the databases. Uses MDBX, not LMDB.

### how use

run:
```bash
git clone https://github.com/ViktoriusOnTop/clube.git
cd clube
cargo run
```
pretty easy :D

### what about the frontend
run this:
```bash
git clone https://github.com/VK-WINNER/ClubCreateTest
```
then these 2 in different terminals
```bash
cd ClubCreateTest
cd frontend
npm install
npm install vite #im not really a frontend guy so idk if you need this
npm run dev #starts on 1298 by default
```
and
```bash
cd ClubCreateTest
cd backend
cargo run
```
change the URL BASE to your own thingy


### AI disclosure
i used ai for some features near the end, as i did not have time to complete them amongst all my schoolwork so thats sad

i may rewrite them by hand later but not rn