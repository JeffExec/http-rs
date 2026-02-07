console.log('Static JavaScript loaded from http-rs!');

document.addEventListener('DOMContentLoaded', () => {
    const p = document.createElement('p');
    p.textContent = 'JavaScript is working! Timestamp: ' + new Date().toISOString();
    p.style.color = '#4CAF50';
    document.body.appendChild(p);
});
